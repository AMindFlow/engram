use serde_json::Value;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

struct Fixture {
    root: PathBuf,
    home: PathBuf,
    vault: PathBuf,
    repo: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!(
            "engram-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root).unwrap();
        let home = root.join("home");
        let repo = home.join("repo");
        fs::create_dir_all(&repo).unwrap();
        let vault = root.join("vault");
        Self {
            root,
            home,
            vault,
            repo,
        }
    }

    fn command(&self, program: &str) -> Command {
        let mut command = Command::new(program);
        command
            .current_dir(&self.root)
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap())
            .env("HOME", &self.home)
            .env("USERPROFILE", &self.home)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", self.home.join(".gitconfig"));
        command
    }

    fn cli(&self) -> Command {
        self.command(env!("CARGO_BIN_EXE_engram"))
    }

    fn run(&self, args: &[&str], code: i32) -> String {
        run(self.cli().arg("--vault").arg(&self.vault).args(args), code)
    }

    fn init(&self) {
        run(self.cli().arg("init").arg("--target").arg(&self.vault), 0);
    }

    fn write(&self, path: &str, contents: &str) {
        write(&self.vault.join(path), contents);
    }

    fn config(&self) -> PathBuf {
        self.home.join(".config/engram/config.toml")
    }

    fn configure(&self, extra: &str) {
        write(
            &self.config(),
            &format!(
            "host = \"test-host\"\ndefault_vault = \"primary\"\n[vaults]\nprimary = {:?}\n{extra}",
            self.vault.to_str().unwrap()
        ),
        );
    }

    fn context(&self, args: &[&str], code: i32) -> Value {
        let mut base = vec![
            "context",
            "--cwd",
            self.repo.to_str().unwrap(),
            "--format",
            "json",
        ];
        base.extend_from_slice(args);
        json(&self.run(&base, code))
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        if std::thread::panicking() {
            eprintln!("Fixture retained at {}", self.root.display());
        } else {
            fs::remove_dir_all(&self.root).unwrap();
        }
    }
}

fn write(path: &Path, contents: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, contents).unwrap();
}

fn run(command: &mut Command, code: i32) -> String {
    let output = command.output().unwrap();
    stdout(output, code)
}

fn stdout(output: Output, code: i32) -> String {
    assert_eq!(output.status.code(), Some(code), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
}

fn json(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or_else(|err| panic!("{err}: {text}"))
}

#[test]
fn init_creates_layout_and_protects_existing_contents() {
    let f = Fixture::new();
    f.write("existing.txt", "keep");
    let mut init = f.cli();
    init.arg("init")
        .arg("--target")
        .arg(&f.vault)
        .arg("--obsidian");
    run(&mut init, 1);
    assert!(!f.vault.join("engram.toml").exists());
    run(init.arg("--allow-nonempty"), 0);
    for path in [
        "00-inbox/atoms",
        "00-inbox/captures",
        "10-me",
        "20-env",
        "30-craft",
        "40-projects",
        "50-workbench/briefs",
        "50-workbench/drafts",
        "90-archive",
        "99-assets",
    ] {
        assert!(f.vault.join(path).is_dir(), "{path}");
    }
    for path in ["engram.toml", "AGENTS.md"] {
        assert!(!fs::read_to_string(f.vault.join(path)).unwrap().is_empty());
    }
    for path in ["CLAUDE.md", "GEMINI.md"] {
        assert_eq!(
            fs::read_to_string(f.vault.join(path)).unwrap().trim(),
            "@AGENTS.md"
        );
    }
    let settings = json(&fs::read_to_string(f.vault.join(".obsidian/app.json")).unwrap());
    assert_eq!(settings["useMarkdownLinks"], true);
    assert_eq!(settings["newLinkFormat"], "relative");
    assert_eq!(
        fs::read_to_string(f.vault.join("existing.txt")).unwrap(),
        "keep"
    );
    f.run(&["check", "--strict"], 0);
}

#[test]
fn config_and_vault_precedence_is_observable_in_receipt() {
    let f = Fixture::new();
    f.init();
    assert!(!f.vault.join(".obsidian").exists());
    let second = f.root.join("second");
    run(f.cli().arg("init").arg("--target").arg(&second), 0);
    f.configure("");
    let alternate = f.root.join("alternate.toml");
    write(
        &alternate,
        &format!(
            "host = \"alternate\"\ndefault_vault = \"other\"\n[vaults]\nother = {:?}\n",
            second.to_str().unwrap()
        ),
    );
    let v_canon = fs::canonicalize(&f.vault).unwrap();
    let s_canon = fs::canonicalize(&second).unwrap();
    let mut cmd = f.cli();
    cmd.args(["context", "--format", "json"]);
    let default = json(&run(&mut cmd, 0));
    assert_eq!(default["vault"], v_canon.to_str().unwrap());
    assert_eq!(default["host"], "test-host");
    let from_env = json(&run(cmd.env("ENGRAM_CONFIG", &alternate), 0));
    assert_eq!(from_env["vault"], s_canon.to_str().unwrap());
    assert_eq!(from_env["host"], "alternate");
    let selected = json(&run(
        cmd.arg("--config")
            .arg(f.config())
            .env("ENGRAM_VAULT", &second),
        0,
    ));
    assert_eq!(selected["host"], "test-host");
    assert_eq!(selected["vault"], s_canon.to_str().unwrap());
    let named = json(&run(cmd.args(["--vault", "primary"]), 0));
    assert_eq!(named["vault"], v_canon.to_str().unwrap());
    for args in [
        &["check", "--config", "absent.toml"][..],
        &["check", "--vault", "unknown"],
        &["check", "--vault", f.repo.to_str().unwrap()],
        &["check", "--format", "html"],
        &["unknown"],
    ] {
        run(f.cli().args(args), 2);
    }
}

#[test]
fn bind_uses_git_identity_and_preserves_repo_and_existing_project() {
    let f = Fixture::new();
    f.init();
    let mut git = f.command("git");
    git.current_dir(&f.repo);
    run(git.arg("init"), 0);
    run(
        f.command("git").current_dir(&f.repo).args([
            "remote",
            "add",
            "origin",
            "git@Git.Example:Org/Repo.git",
        ]),
        0,
    );
    let mut bind = f.cli();
    bind.args(["bind", "sample", "--vault"])
        .arg(&f.vault)
        .arg("--cwd")
        .arg(&f.repo)
        .args([
            "--type",
            "repo",
            "--summary",
            "Sample project",
            "--constraint",
            "Retain history",
        ]);
    run(&mut bind, 0);
    let file = f.vault.join("40-projects/sample/README.md");
    let project = fs::read_to_string(&file).unwrap();
    for field in [
        "git.example/org/repo",
        "Sample project",
        "Retain history",
    ] {
        assert!(project.contains(field), "{project}");
    }
    assert!(!project.contains("kind: project"), "redundant kind should be omitted: {project}");
    assert!(!project.contains("id: proj-sample"), "redundant id should be omitted: {project}");
    run(&mut bind, 1);
    assert_eq!(fs::read_to_string(&file).unwrap(), project);
    run(bind.arg("--force"), 0);
    assert_eq!(fs::read_dir(&f.repo).unwrap().count(), 1);
    assert_eq!(f.context(&[], 0)["matched_project"], "proj-sample");
    let infra = f.home.join("infra");
    fs::create_dir(&infra).unwrap();
    f.run(
        &[
            "bind",
            "local",
            "--cwd",
            infra.to_str().unwrap(),
            "--type",
            "infra",
            "--summary",
            "Local services",
        ],
        0,
    );
    let local = fs::read_to_string(f.vault.join("40-projects/local/README.md")).unwrap();
    assert!(local.contains("$HOME/infra"), "{local}");
    assert!(!local.contains(f.home.to_str().unwrap()));
}

fn capture(f: &Fixture) -> Command {
    let mut cmd = f.cli();
    cmd.arg("capture").arg("--vault").arg(&f.vault).args([
        "--category",
        "feedback",
        "--authority",
        "user-confirmed",
        "--scope",
        "global",
        "--summary",
        "Keep drafts",
        "--slug",
        "drafts",
        "--facets",
        "rust,cli",
    ]);
    cmd
}

#[test]
fn capture_creates_unique_complete_atoms_in_parallel() {
    let f = Fixture::new();
    f.init();
    let mut children = Vec::new();
    for i in 0..8 {
        children.push(
            capture(&f)
                .args(["--body", &format!("Draft {i}")])
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .spawn()
                .unwrap(),
        );
    }
    let mut ids = HashSet::new();
    let mut paths = HashSet::new();
    for (i, child) in children.into_iter().enumerate() {
        let output = stdout(child.wait_with_output().unwrap(), 0);
        let field = |prefix: &str| {
            output
                .lines()
                .find_map(|line| line.strip_prefix(prefix))
                .unwrap()
                .trim()
        };
        let id = field("engram-ref:");
        let suffix = id.strip_prefix("obs-").unwrap();
        let (date, code) = suffix.split_once('-').unwrap();
        assert!(date.len() == 8 && date.bytes().all(|b| b.is_ascii_digit()));
        assert!(
            code.len() == 6
                && code
                    .bytes()
                    .all(|b| b.is_ascii_digit() || b.is_ascii_lowercase())
        );
        assert!(ids.insert(id.to_owned()), "{id}");
        let path = field("path:");
        assert!(
            path.starts_with("00-inbox/atoms/") && path.ends_with(".md"),
            "{path}"
        );
        assert!(paths.insert(path.to_owned()), "{path}");
        let doc = fs::read_to_string(f.vault.join(path)).unwrap();
        for value in [
            "user-confirmed",
            "Keep drafts",
            "rust",
            "cli",
            &format!("Draft {i}"),
        ] {
            assert!(doc.contains(value), "{doc}");
        }
        assert!(!doc.contains(&format!("id: {id}")), "id should be inferred from filename: {doc}");
        assert!(!doc.contains("kind: atom"), "kind should be inferred from path: {doc}");
        assert!(!doc.contains("category: feedback"), "category should be inferred from filename: {doc}");
        assert!(!doc.contains("scope: global"), "default global scope should be omitted: {doc}");
    }
    assert_eq!(
        fs::read_dir(f.vault.join("00-inbox/atoms"))
            .unwrap()
            .count(),
        8
    );
    f.run(&["check", "--strict"], 0);
}

#[test]
fn capture_rejects_sensitive_and_invalid_input_before_writing() {
    let f = Fixture::new();
    f.init();
    let secret = format!("ghp_{}", "z".repeat(36));
    let body = f.root.join("body.txt");
    write(&body, &secret);
    for args in [
        &["--body", &secret][..],
        &["--body", "/Users/alice/private"],
        &["--body-file", body.to_str().unwrap()],
        &["--body", "safe", "--visual-ref", "../outside.png"],
        &["--body", "safe", "--visual-ref", "99-assets/missing.png"],
        &["--body", "safe", "--source", &secret],
    ] {
        let output = capture(&f).args(args).output().unwrap();
        assert_eq!(output.status.code(), Some(1), "{args:?}");
        assert!(!String::from_utf8_lossy(&output.stdout).contains(&secret));
        assert!(!String::from_utf8_lossy(&output.stderr).contains(&secret));
        assert_eq!(
            fs::read_dir(f.vault.join("00-inbox/atoms"))
                .unwrap()
                .count(),
            0
        );
    }
    run(
        capture(&f).args(["--body", "safe", "--body-file", body.to_str().unwrap()]),
        2,
    );
    assert_eq!(
        fs::read_dir(f.vault.join("00-inbox/atoms"))
            .unwrap()
            .count(),
        0
    );
    write(&body, "Safe body");
    f.write("99-assets/picture.png", "synthetic");
    run(
        capture(&f).arg("--body-file").arg(&body).args([
            "--source",
            "review",
            "--visual-ref",
            "99-assets/picture.png",
        ]),
        0,
    );
    let entry = fs::read_dir(f.vault.join("00-inbox/atoms"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap();
    let doc = fs::read_to_string(entry.path()).unwrap();
    for value in ["Safe body", "review", "99-assets/picture.png"] {
        assert!(doc.contains(value), "{doc}");
    }
}

const PROJECT: &str = "\
---
kind: project
id: proj-sample
type: repo
status: active
summary: Sample project
match: [\"$HOME/repo\"]
constraints: [Retain history]
requires_cap: [cap-rust]
applies: [craft-rust]
incorporates: [obs-20240101-oldold]
---
Project body
[Unrelated](../../30-craft/other.md)
";

const CAPABILITY: &str = "\
---
kind: capability
id: cap-rust
summary: Rust toolchain
read_when: [rust]
requires_local: true
---
Local toolchain
";

const CRAFT: &str = "\
---
kind: craft
id: craft-rust
summary: Rust style
read_when: [rust]
---
Use clear names
";

const ATOM: &str = "\
---
kind: atom
id: obs-20240101-aaaaaa
category: feedback
authority: user-confirmed
scope: repo:proj-sample
summary: Keep drafts
created: 2024-01-01
facets: [rust]
supersedes: [obs-20240101-gone00]
---
Draft instructions
";

fn project_fixture() -> Fixture {
    let f = Fixture::new();
    f.init();
    f.write(
        "10-me/CORE.md",
        "---\nkind: core\nid: core\nsummary: Core\n---\nCore instructions\n",
    );
    f.write("40-projects/sample/README.md", PROJECT);
    f.write("20-env/cap.md", CAPABILITY);
    f.write("30-craft/style.md", CRAFT);
    f.write(
        "30-craft/other.md",
        &CRAFT.replace("craft-rust", "craft-other"),
    );
    f.write("00-inbox/atoms/first.md", ATOM);
    f.run(&["index"], 0);
    f
}

#[test]
fn check_distinguishes_warnings_from_errors_and_allows_historical_references() {
    let f = project_fixture();
    f.run(&["check", "--strict"], 0);
    f.write(
        "50-workbench/drafts/note.md",
        "---\nkind: draft\nsummary: Draft\ncreated: 2024-01-01\n---\n```\n/Users/alice/code\n```\n",
    );
    f.run(&["check", "--strict"], 0);
    f.write(
        "50-workbench/drafts/note.md",
        "---\nkind: draft\nsummary: Draft\ncreated: 2024-01-01\n---\n/Users/alice/plain\n[[style]]\n",
    );
    let warnings = json(&f.run(&["check", "--format", "json"], 0));
    assert!(warnings.to_string().contains("note.md"), "{warnings}");
    f.run(&["check", "--strict", "--format", "text"], 1);
    f.write(
        "50-workbench/drafts/note.md",
        "---\nkind: draft\nsummary: Draft\ncreated: 2024-01-01\n---\n[[missing]]\n",
    );
    f.run(&["check"], 1);
    f.write(
        "50-workbench/drafts/note.md",
        "---\nkind: draft\nsummary: Draft\ncreated: 2024-01-01\n---\n[[style]]\n",
    );
    f.write(
        "30-craft/second/style.md",
        &CRAFT.replace("craft-rust", "craft-second"),
    );
    f.run(&["check"], 1);
}

#[test]
fn check_reports_invalid_metadata_references_and_secrets_in_code() {
    let f = project_fixture();
    let secret = format!("ghp_{}", "z".repeat(36));
    for (path, invalid) in [
        ("CLAUDE.md", "stale".to_string()),
        ("30-craft/other.md", CRAFT.to_string()),
        (
            "40-projects/sample/README.md",
            PROJECT.replace("cap-rust", "cap-missing"),
        ),
        (
            "40-projects/sample/README.md",
            PROJECT.replace("craft-rust", "craft-missing"),
        ),
        (
            "40-projects/sample/README.md",
            PROJECT.replace("other.md", "absent.md"),
        ),
        ("10-me/CORE.md", "---\nkind: core\nid: core\n---\n".to_string()),
        (
            "00-inbox/atoms/first.md",
            format!("{ATOM}\n```text\n{secret}\n```\n"),
        ),
    ] {
        let valid = fs::read_to_string(f.vault.join(path)).unwrap();
        f.write(path, &invalid);
        let result = json(&f.run(&["check", "--format", "json"], 1));
        assert!(!result.to_string().contains(&secret));
        f.write(path, &valid);
        f.run(&["check"], 0);
    }
    f.write("misc/stray.md", "---\nsummary: Missing kind outside managed role\n---\nBody.\n");
    let stray = json(&f.run(&["check", "--format", "json"], 1));
    assert!(stray.to_string().contains("missing required frontmatter key 'kind'"), "{stray}");
    fs::remove_file(f.vault.join("misc/stray.md")).unwrap();
}

#[test]
fn context_loads_explicit_dependencies_and_prioritizes_applicable_atoms() {
    let f = project_fixture();
    f.write(
        "40-projects/sample/sibling.md",
        "---\nkind: craft\nid: sibling\nsummary: Work notes\nread_when: [rust]\nfacets: [rust]\n---\nSibling body\n",
    );
    f.write(
        "00-inbox/atoms/newer.md",
        &ATOM
            .replace("aaaaaa", "bbbbbb")
            .replace("2024-01-01", "2024-02-01")
            .replace("Keep drafts", "Discard drafts"),
    );
    f.write(
        "00-inbox/atoms/inferred.md",
        &ATOM
            .replace("aaaaaa", "cccccc")
            .replace("2024-01-01", "2024-03-01")
            .replace("user-confirmed", "agent-inferred"),
    );
    f.write(
        "00-inbox/atoms/unrelated.md",
        &ATOM
            .replace("aaaaaa", "dddddd")
            .replace("[rust]", "[python]"),
    );
    let receipt = f.context(
        &[
            "--facets",
            "rust",
            "--require",
            "obs-20240101-oldold",
            "--require",
            "craft-rust,obs-20240101-aaaaaa",
        ],
        0,
    );
    for field in [
        "vault",
        "host",
        "cwd",
        "facets",
        "matched_project",
        "ambiguous_matches",
        "constraints",
        "loaded_ids",
        "suppressed_count",
        "capabilities",
        "conflicts",
        "omitted_by_budget",
        "missing_required",
        "warnings",
        "inbox_pending",
    ] {
        assert!(receipt.get(field).is_some(), "{field} missing: {receipt}");
    }
    assert_eq!(receipt["matched_project"], "proj-sample");
    assert!(receipt["constraints"]
        .to_string()
        .contains("Retain history"));
    assert!(receipt["missing_required"].as_array().unwrap().is_empty());
    let loaded = receipt["loaded_ids"].as_array().unwrap();
    let mut cursor = 0;
    for id in [
        "core",
        "proj-sample",
        "cap-rust",
        "craft-rust",
        "obs-20240101-aaaaaa",
        "obs-20240101-bbbbbb",
        "obs-20240101-cccccc",
    ] {
        let index = loaded[cursor..]
            .iter()
            .position(|value| value == id)
            .unwrap_or_else(|| panic!("{id} missing or out of order: {loaded:?}"));
        cursor += index + 1;
    }
    for id in ["sibling", "craft-other", "obs-20240101-dddddd"] {
        assert!(!loaded.iter().any(|value| value == id), "{loaded:?}");
    }
    assert!(
        receipt["previews"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["id"] == "sibling" && p["tier"] == "project"),
        "sibling should route in L1 project tier: {receipt}"
    );
    assert!(
        receipt["conflicts"].as_array().unwrap().is_empty(),
        "pseudo-semantic conflict heuristic should be removed: {receipt}"
    );
    let md = f.run(
        &[
            "context",
            "--cwd",
            f.repo.to_str().unwrap(),
            "--facets",
            "rust",
            "--format",
            "md",
        ],
        0,
    );
    for content in [
        "Core instructions",
        "Project body",
        "Available to Read (Not Loaded)",
        "read_when: rust",
        "Draft instructions",
    ] {
        assert!(md.contains(content), "{md}");
    }
}

#[test]
fn context_preserves_constraints_and_reports_omissions_and_missing_visuals() {
    let f = project_fixture();
    f.write(
        "00-inbox/atoms/first.md",
        &ATOM.replace("facets:", "visual_ref: 99-assets/missing.png\nfacets:"),
    );
    let full = f.context(&["--facets", "rust"], 0);
    assert!(
        full["warnings"].to_string().contains("missing.png"),
        "{full}"
    );
    let limited = f.context(&["--budget", "0", "--require", "craft-rust"], 3);
    assert_eq!(limited["constraints"], full["constraints"]);
    assert!(limited["omitted_by_budget"]
        .to_string()
        .contains("craft-rust"));
    assert!(limited["missing_required"]
        .to_string()
        .contains("craft-rust"));
    assert!(!limited["loaded_ids"].to_string().contains("craft-rust"));
}

#[test]
fn context_never_selects_an_ambiguous_project() {
    let f = project_fixture();
    f.write(
        "40-projects/other/README.md",
        &PROJECT.replace("proj-sample", "proj-other"),
    );
    let receipt = f.context(&[], 0);
    assert!(receipt["matched_project"].is_null(), "{receipt}");
    for id in ["proj-sample", "proj-other"] {
        assert!(receipt["ambiguous_matches"].to_string().contains(id));
        assert!(!receipt["loaded_ids"].to_string().contains(id));
    }
}

#[test]
fn capability_probes_are_opt_in_and_missing_requirements_take_precedence() {
    let f = project_fixture();
    let marker = f.root.join("probe-ran");
    f.configure(&format!(
        "[capabilities.cap-rust]\nprobe = \"echo ok > '{}' \"\n",
        marker.display()
    ));
    let unprobed = f.context(&[], 0);
    assert!(unprobed["capabilities"]
        .to_string()
        .contains("RESOLVED_UNPROBED"));
    assert!(!marker.exists());
    let success = f.context(&["--probe", "--strict-caps"], 0);
    assert!(success["capabilities"].to_string().contains("PROBE_OK"));
    assert_eq!(fs::read_to_string(marker).unwrap().trim(), "ok");
    f.configure("[capabilities.cap-rust]\nprobe = \"exit 7\"\n");
    let failed = f.context(&["--probe", "--strict-caps"], 4);
    assert!(failed["capabilities"].to_string().contains("PROBE_FAILED"));
    f.configure("");
    let unresolved = f.context(&["--strict-caps"], 4);
    assert!(unresolved["capabilities"]
        .to_string()
        .contains("UNRESOLVED_CAPABILITY"));
    let missing = f.context(&["--strict-caps", "--require", "unknown-id"], 3);
    assert!(missing["missing_required"]
        .to_string()
        .contains("unknown-id"));
}

#[test]
fn doctor_reports_config_skill_and_check_state() {
    let f = project_fixture();
    f.configure("[capabilities.cap-rust]\nprobe = \"exit 0\"\n");
    let args = ["doctor", "--format", "json", "--probe"];
    let missing = json(&f.run(&args, 0));
    let skill = f.home.join(".agents/skills/engram/SKILL.md");
    write(&skill, "# Synthetic skill\n");
    let present = json(&f.run(&args, 0));
    assert_ne!(missing, present);
    for value in ["test-host", "PROBE_OK", f.vault.to_str().unwrap()] {
        assert!(present.to_string().contains(value), "{present}");
    }
    f.write("GEMINI.md", "stale");
    f.run(&["doctor", "--format", "text"], 1);
}
