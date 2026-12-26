use engram::frontmatter::{parse, quote_yaml_scalar};
use engram::project_match::normalize_remote;

#[test]
fn parses_bounded_frontmatter_with_both_list_styles_and_crlf() {
    let doc = [
        "---",
        "id: obs-example # comment",
        "kind: atom",
        "summary: 'Keep # marks: and ''quotes'''",
        "facets: [rust, \"a,b\", 'one # two'] # comment",
        "tags:",
        "- first",
        "- second # comment",
        "read_when:",
        "  - \"Path: source\"",
        "  - other",
        "requires_local: true",
        "custom_key: retained",
        "---",
        "id: body",
    ]
    .join("\r\n");
    let (meta, body_start) = parse(&doc, 14).unwrap();
    assert_eq!(body_start, 14);
    assert_eq!(meta.id.as_deref(), Some("obs-example"));
    assert_eq!(meta.kind.as_deref(), Some("atom"));
    assert_eq!(meta.summary.as_deref(), Some("Keep # marks: and 'quotes'"));
    assert_eq!(meta.facets, ["rust", "a,b", "one # two"]);
    assert_eq!(meta.tags, ["first", "second"]);
    assert_eq!(meta.read_when, ["Path: source", "other"]);
    assert!(meta.requires_local);
    assert!(meta.raw_keys.iter().any(|key| key == "id"));
    assert_eq!(meta.unknown_keys, ["custom_key"]);
    assert!(parse(&doc, 13).is_err());
}

#[test]
fn rejects_invalid_headers_at_the_offending_line() {
    for (doc, line) in [
        ("---\nid: one\nid: two\n---", 3),
        ("---\ntags:\n\t- item\n---", 3),
        ("---\nsummary: |\n  block\n---", 2),
        ("---\nsummary: >\n  folded\n---", 2),
        ("---\nsummary: \"unterminated\n---", 2),
    ] {
        let error = parse(doc, 20).unwrap_err();
        assert!(
            error
                .split(|c: char| !c.is_ascii_digit())
                .any(|n| n.parse::<usize>() == Ok(line)),
            "{doc:?}: {error}"
        );
    }
    assert!(parse("---\nid: one\nbody", 20).is_err());
}

#[test]
fn scalar_quoting_preserves_yaml_punctuation_and_unicode() {
    for value in [
        "# note",
        "a: b",
        "a 'quote' and \"double\"",
        "中文 📝",
        "[a, b]",
        "a\\b",
    ] {
        let encoded = quote_yaml_scalar(value);
        let text = format!("---\nsummary: {encoded}\n---\n");
        let (meta, _) = parse(&text, 3).unwrap();
        assert_eq!(meta.summary.as_deref(), Some(value));
    }
}

#[test]
fn remote_identity_is_independent_of_transport_and_credentials() {
    for remote in [
        "git@Git.Example:Org/Repo.git",
        "ssh://git@git.example/Org/Repo.git/",
        "http://git.example/org/repo/",
        "https://user@GIT.EXAMPLE/ORG/REPO.git",
    ] {
        assert_eq!(
            normalize_remote(remote).as_deref(),
            Some("git.example/org/repo"),
            "{remote}"
        );
    }
    for remote in [
        "ssh://git@Git.Example:2222/Org/Repo.git",
        "https://user@git.example:2222/org/repo/",
    ] {
        assert_eq!(
            normalize_remote(remote).as_deref(),
            Some("git.example:2222/org/repo"),
            "{remote}"
        );
    }
    for remote in ["", "../repo.git", "file:///tmp/repo.git", "https://"] {
        assert_eq!(normalize_remote(remote), None, "{remote}");
    }
}
