use engram::capture::has_home_path;
use engram::frontmatter::{parse, quote_yaml_scalar};
use serde_json::Value;
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

struct TempFixture(PathBuf);

impl TempFixture {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!(
            "engram-reg-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&root).unwrap();
        Self(root)
    }
    fn cli(&self) -> Command {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_engram"));
        cmd.env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap())
            .env("HOME", &self.0)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", self.0.join(".gitconfig"));
        cmd
    }
}

impl Drop for TempFixture {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
}

#[test]
fn yaml_comma_and_unicode_escapes_are_strict() {
    let text = format!(
        "---\nconstraints: [{}]\nsummary: \"\\u0041 ok\"\n---\n",
        quote_yaml_scalar("Ask first, then deploy")
    );
    let (meta, _) = parse(&text, 10).unwrap();
    assert_eq!(meta.constraints, ["Ask first, then deploy"]);
    assert_eq!(meta.summary.as_deref(), Some("A ok"));
    assert!(parse("---\nsummary: \"bad\\q\"\n---\n", 10).is_err());
}

#[test]
fn home_path_detection_covers_linux_and_windows_variants() {
    assert!(has_home_path("/Users/alice/secret"));
    assert!(has_home_path("/home/alice/secret"));
    assert!(has_home_path("C:\\Users\\Alice\\secret"));
    assert!(has_home_path("c:/users/Alice/secret"));
    assert!(!has_home_path("/Users/<name>/docs"));
}

#[test]
fn codesktop_env_does_not_recurse_and_nested_secrets_are_redacted() {
    let f = TempFixture::new();
    let vault = f.0.join("vault");
    let cfg = f.0.join("config.toml");
    let out = f.cli().args(["init", "--target"]).arg(&vault).output().unwrap();
    assert!(out.status.success());
    fs::write(
        &cfg,
        format!(
            "default_vault = {:?}\n[capabilities.demo]\nconnection = {{ token = \"super-secret-xyz\", host = \"box1\" }}\n",
            vault.to_str().unwrap()
        ),
    )
    .unwrap();
    let out = f
        .cli()
        .env("CODESKTOP", f.0.join("repos"))
        .args(["doctor", "--config"])
        .arg(&cfg)
        .args(["--format", "json"])
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.contains("box1"), "{text}");
    assert!(!text.contains("super-secret-xyz"), "{text}");
    let v: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(v["check_errors"], 0);
}

#[test]
fn bad_role_escape_and_missing_bridge_are_rejected() {
    let f = TempFixture::new();
    let vault = f.0.join("vault");
    assert!(f.cli().args(["init", "--target"]).arg(&vault).output().unwrap().status.success());
    fs::remove_file(vault.join("CLAUDE.md")).unwrap();
    let chk = f.cli().args(["check", "--vault"]).arg(&vault).output().unwrap();
    assert_eq!(chk.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&chk.stdout).contains("CLAUDE.md"));
    fs::write(vault.join("CLAUDE.md"), "@AGENTS.md\n").unwrap();
    fs::write(
        vault.join("engram.toml"),
        "version = 1\n[roles]\natoms = \"../outside\"\n",
    )
    .unwrap();
    let chk2 = f.cli().args(["check", "--vault"]).arg(&vault).output().unwrap();
    assert_eq!(chk2.status.code(), Some(2));
}

#[test]
fn suppressed_project_and_duplicate_require_are_not_accepted() {
    let f = TempFixture::new();
    let vault = f.0.join("vault");
    let repo = f.0.join("repo");
    fs::create_dir_all(&repo).unwrap();
    assert!(f.cli().args(["init", "--target"]).arg(&vault).output().unwrap().status.success());
    let proj_old = vault.join("40-projects/old/README.md");
    let proj_new = vault.join("40-projects/new/README.md");
    fs::create_dir_all(proj_old.parent().unwrap()).unwrap();
    fs::create_dir_all(proj_new.parent().unwrap()).unwrap();
    fs::write(
        &proj_old,
        format!(
            "---\nid: proj-old\nkind: project\ntype: repo\nstatus: active\nsummary: Old\nmatch: [{}]\nconstraints: [OLD_ONLY]\n---\n",
            quote_yaml_scalar(repo.to_str().unwrap())
        ),
    )
    .unwrap();
    fs::write(
        &proj_new,
        format!(
            "---\nid: proj-new\nkind: project\ntype: repo\nstatus: active\nsummary: New\nmatch: [{}]\nsupersedes: [proj-old]\nconstraints: [NEW_ONLY]\n---\n",
            quote_yaml_scalar(repo.to_str().unwrap())
        ),
    )
    .unwrap();
    let ctx = f
        .cli()
        .args(["context", "--vault"])
        .arg(&vault)
        .arg("--cwd")
        .arg(&repo)
        .args(["--format", "json"])
        .output()
        .unwrap();
    assert_eq!(ctx.status.code(), Some(0), "{ctx:?}");
    let v: Value = serde_json::from_slice(&ctx.stdout).unwrap();
    assert_eq!(v["matched_project"], "proj-new");
    assert_eq!(v["constraints"][0], "NEW_ONLY");

    // Duplicate ID must never satisfy --require.
    fs::write(
        vault.join("00-inbox/atoms/a.md"),
        "---\nid: obs-dup\nkind: atom\ncategory: taste\nauthority: user-confirmed\nscope: global\nsummary: A\ncreated: 2026-12-26\nfacets: [ui]\n---\n",
    )
    .unwrap();
    fs::write(
        vault.join("00-inbox/atoms/b.md"),
        "---\nid: obs-dup\nkind: atom\ncategory: taste\nauthority: user-confirmed\nscope: global\nsummary: B\ncreated: 2026-12-26\nfacets: [ui]\n---\n",
    )
    .unwrap();
    let dup = f
        .cli()
        .args(["context", "--vault"])
        .arg(&vault)
        .args(["--cwd"])
        .arg(&repo)
        .args(["--facets", "ui", "--require", "obs-dup", "--format", "json"])
        .output()
        .unwrap();
    assert_eq!(dup.status.code(), Some(3), "{dup:?}");
    let dv: Value = serde_json::from_slice(&dup.stdout).unwrap();
    assert_eq!(dv["missing_required"][0]["reason"], "ambiguous_duplicate_id");
}

#[cfg(unix)]
#[test]
fn probe_handles_background_descendant_holding_stdout() {
    let (ok, out) = engram::doctor::run_probe("(sleep 30 &) ; echo ready", 2000);
    assert!(ok, "expected fast success even with lingering descendant: {out}");
    assert!(out.contains("ready"), "{out}");
}

#[test]
fn secret_scanner_avoids_word_false_positives_and_catches_more_tokens() {
    use engram::capture::find_secret;
    for safe in [
        "task-implementation-plan",
        "disk-cleanup-script-v2",
        "flask-sqlalchemy-setup-guide",
        "risk-assessment-review-notes",
    ] {
        assert!(!find_secret(safe), "false positive on {safe}");
    }
    let bearer = format!("bearer {}", "a".repeat(24));
    let ghs = format!("ghs_{}", "b".repeat(16));
    let sk_live = format!("sk_live_{}", "c".repeat(20));
    let pem = "-----BEGIN EC-CUSTOM PRIVATE KEY-----";
    for bad in [bearer.as_str(), ghs.as_str(), sk_live.as_str(), pem] {
        assert!(find_secret(bad), "missed secret: {bad}");
    }
}

#[test]
fn cli_handles_dash_values_inline_equals_and_exit_code_2() {
    let f = TempFixture::new();
    let vault = f.0.join("vault");
    assert!(f.cli().args(["init", "--target"]).arg(&vault).output().unwrap().status.success());

    let ok = f
        .cli()
        .args([
            "capture",
            "--vault",
            vault.to_str().unwrap(),
            "--category=taste",
            "--authority=user-confirmed",
            "--scope=global",
            "--summary",
            "--strict rejects warnings cleanly",
        ])
        .output()
        .unwrap();
    assert_eq!(ok.status.code(), Some(0), "{ok:?}");

    let bad_cat = f
        .cli()
        .args([
            "capture",
            "--vault",
            vault.to_str().unwrap(),
            "--category=bogus",
            "--authority=user-confirmed",
            "--scope=global",
            "--summary",
            "Valid summary",
        ])
        .output()
        .unwrap();
    assert_eq!(bad_cat.status.code(), Some(2), "{bad_cat:?}");
}

#[test]
fn remote_normalization_and_fork_origin_and_non_git_subdir() {
    use engram::project_match::normalize_remote;
    assert_eq!(
        normalize_remote("ssh://git@github.com:22/Org/Repo.git"),
        normalize_remote("https://github.com:443/org/repo.git")
    );
    assert_eq!(
        normalize_remote("git@github.com:/Org/Repo.git").as_deref(),
        Some("github.com/org/repo")
    );
    assert_eq!(
        normalize_remote("https://[::1]/Org/Repo.git").as_deref(),
        Some("[::1]/org/repo")
    );
    assert_eq!(
        normalize_remote("git://git.example/Org/Repo.git").as_deref(),
        Some("git.example/org/repo")
    );
    assert_eq!(
        normalize_remote("http://git.example:80/Org/Repo.git").as_deref(),
        Some("git.example/org/repo")
    );

    let f = TempFixture::new();
    let vault = f.0.join("vault");
    let proj = f.0.join("my-app");
    let sub = proj.join("packages/ui");
    fs::create_dir_all(&sub).unwrap();
    assert!(f.cli().args(["init", "--target"]).arg(&vault).output().unwrap().status.success());
    assert!(f
        .cli()
        .args(["bind", "my-app", "--vault"])
        .arg(&vault)
        .args(["--cwd"])
        .arg(&proj)
        .output()
        .unwrap()
        .status
        .success());
    let ctx = f
        .cli()
        .args(["context", "--vault"])
        .arg(&vault)
        .args(["--cwd"])
        .arg(&sub)
        .args(["--format", "json"])
        .output()
        .unwrap();
    assert_eq!(ctx.status.code(), Some(0), "{ctx:?}");
    let v: Value = serde_json::from_slice(&ctx.stdout).unwrap();
    assert_eq!(v["matched_project"], "proj-my-app");

    // Fork repo: bind should prefer origin over upstream.
    let fork = f.0.join("fork");
    fs::create_dir_all(&fork).unwrap();
    assert!(Command::new("git").args(["-C", fork.to_str().unwrap(), "init"]).output().unwrap().status.success());
    assert!(Command::new("git").args(["-C", fork.to_str().unwrap(), "remote", "add", "origin", "git@github.com:me/tool.git"]).output().unwrap().status.success());
    assert!(Command::new("git").args(["-C", fork.to_str().unwrap(), "remote", "add", "upstream", "git@github.com:org/tool.git"]).output().unwrap().status.success());
    assert!(f.cli().args(["bind", "my-fork", "--vault"]).arg(&vault).args(["--cwd"]).arg(&fork).output().unwrap().status.success());
    let readme = fs::read_to_string(vault.join("40-projects/my-fork/README.md")).unwrap();
    assert!(readme.contains("github.com/me/tool"), "{readme}");
    assert!(!readme.contains("github.com/org/tool"), "{readme}");
}

#[test]
fn visual_ref_rejects_private_captures_dir() {
    let f = TempFixture::new();
    let vault = f.0.join("vault");
    assert!(f.cli().args(["init", "--target"]).arg(&vault).output().unwrap().status.success());
    let priv_img = vault.join("00-inbox/captures/secret.png");
    fs::write(&priv_img, "png").unwrap();
    let out = f
        .cli()
        .args([
            "capture",
            "--vault",
            vault.to_str().unwrap(),
            "--category=taste",
            "--authority=user-confirmed",
            "--scope=global",
            "--summary",
            "Should reject captures ref",
            "--visual-ref",
            "00-inbox/captures/secret.png",
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1), "{out:?}");
}
