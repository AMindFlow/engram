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
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(!err.contains("visual_ref: visual_ref"), "double prefix: {err}");
}

#[test]
fn opt_pass_1_context_summary_visual_info_new_and_portable_cap() {
    use engram::vault::inspect_visual_asset;

    let f = TempFixture::new();
    let vault = f.0.join("vault");
    let repo = f.0.join("app");
    let cfg = f.0.join("cfg.toml");
    fs::create_dir_all(&repo).unwrap();
    assert!(f.cli().args(["init", "--target"]).arg(&vault).output().unwrap().status.success());

    // Build all 6 scaffold kinds via `engram new`: empty scaffolds MUST warn under `check --strict`.
    for args in [
        &["new", "core", "core", "--summary", "Core rules"][..],
        &["new", "taste", "ui", "--facets", "ui,review", "--read-when", "Designing or reviewing UI", "--summary", "UI taste"],
        &["new", "capability", "local-box", "--requires-local", "--read-when", "Using local box", "--summary", "Local box"],
        &["new", "capability", "portable-lint", "--read-when", "Running portable lint", "--summary", "Portable linter"],
        &["new", "craft", "debug-io", "--facets", "rust,debug", "--read-when", "Debugging IO errors", "--summary", "IO debugging"],
        &["new", "draft", "rfc-one", "--summary", "RFC one"],
        &["new", "brief", "daily-note", "--summary", "Daily note"],
    ] {
        let out = f.cli().args(args).args(["--vault", vault.to_str().unwrap()]).output().unwrap();
        assert_eq!(out.status.code(), Some(0), "{args:?}: {out:?}");
    }
    let chk_hollow = f.cli().args(["check", "--strict", "--vault", vault.to_str().unwrap()]).output().unwrap();
    assert_eq!(chk_hollow.status.code(), Some(1), "{chk_hollow:?}");
    assert!(String::from_utf8_lossy(&chk_hollow.stdout).contains("hollow curated note"), "{chk_hollow:?}");
    let craft = fs::read_to_string(vault.join("30-craft/debug-io.md")).unwrap();
    assert!(craft.contains("## Diagnostic Path") && craft.contains("## Verified Fix"), "{craft}");

    // Populating curated docs via `--force --body` clears all hollow warnings cleanly.
    for args in [
        &["new", "core", "core", "--force", "--summary", "Core rules", "--body", "Lead with conclusions and verify runtime behavior."][..],
        &["new", "taste", "ui", "--force", "--facets", "ui,review", "--read-when", "Designing or reviewing UI", "--summary", "UI taste", "--body", "Keep borders hairline (1px) with zero heavy shadows."],
        &["new", "capability", "local-box", "--force", "--requires-local", "--read-when", "Using local box", "--summary", "Local box", "--body", "Host-specific target configured outside the synced vault."],
        &["new", "capability", "portable-lint", "--force", "--read-when", "Running portable lint", "--summary", "Portable linter", "--body", "Shared lint conventions needing no host binding."],
        &["new", "craft", "debug-io", "--force", "--facets", "rust,debug", "--read-when", "Debugging IO errors", "--summary", "IO debugging", "--body", "1. Check permissions\n2. Check disk space\n3. Verify atomic rename."],
    ] {
        let out = f.cli().args(args).args(["--vault", vault.to_str().unwrap()]).output().unwrap();
        assert_eq!(out.status.code(), Some(0), "{args:?}: {out:?}");
    }
    let chk = f.cli().args(["check", "--strict", "--vault", vault.to_str().unwrap()]).output().unwrap();
    assert_eq!(chk.status.code(), Some(0), "{chk:?}");

    // Minimal valid 1x1 PNG vs 64x64 PNG header inspection.
    let make_png = |w: u32, h: u32| {
        let mut bytes = b"\x89PNG\r\n\x1a\n\x00\x00\x00\x0dIHDR".to_vec();
        bytes.extend_from_slice(&w.to_be_bytes());
        bytes.extend_from_slice(&h.to_be_bytes());
        bytes.extend_from_slice(&[8, 2, 0, 0, 0, 0, 0, 0, 0]);
        bytes
    };
    let tiny = vault.join("99-assets/tiny.png");
    let full = vault.join("99-assets/full.png");
    fs::write(&tiny, make_png(1, 1)).unwrap();
    fs::write(&full, make_png(64, 64)).unwrap();
    assert!(inspect_visual_asset(&tiny).is_tiny_placeholder());
    assert!(!inspect_visual_asset(&full).is_tiny_placeholder());
    assert_eq!(inspect_visual_asset(&full).summary(), "PNG 64x64 px, 33 bytes");

    // Bind repo with BOTH a portable capability (requires_local=false) and a local-only capability.
    assert!(f
        .cli()
        .args([
            "bind",
            "app",
            "--vault",
            vault.to_str().unwrap(),
            "--cwd",
            repo.to_str().unwrap(),
            "--cap",
            "cap-portable-lint,cap-local-box",
        ])
        .output()
        .unwrap()
        .status
        .success());
    fs::write(&cfg, format!("default_vault = {:?}\n", vault.to_str().unwrap())).unwrap();

    // Doctor reports unbound local cap (NOT portable one!).
    let doc = f.cli().args(["doctor", "--config", cfg.to_str().unwrap(), "--format", "json"]).output().unwrap();
    assert_eq!(doc.status.code(), Some(0), "{doc:?}");
    let dv: Value = serde_json::from_slice(&doc.stdout).unwrap();
    assert_eq!(dv["unbound_local_capabilities"][0], "proj-app:cap-local-box");
    assert_eq!(dv["unbound_local_capabilities"].as_array().unwrap().len(), 1);

    // Summary-only atom with tiny visual_ref: verify summary, metadata, vault path, placeholder warning, and JSON code.
    let cap_out = f
        .cli()
        .args([
            "capture",
            "--vault",
            vault.to_str().unwrap(),
            "--category=taste",
            "--authority=user-confirmed",
            "--scope=repo:proj-app",
            "--facets=ui",
            "--source=studio/test",
            "--visual-ref=99-assets/tiny.png",
            "--summary",
            "Keep blur <= 4px on hero cards",
        ])
        .output()
        .unwrap();
    assert_eq!(cap_out.status.code(), Some(0), "{cap_out:?}");
    let obs_id = String::from_utf8_lossy(&cap_out.stdout)
        .lines()
        .find_map(|l| l.strip_prefix("engram-ref: "))
        .unwrap()
        .trim()
        .to_string();

    let ctx_j = f
        .cli()
        .args([
            "context",
            "--vault",
            vault.to_str().unwrap(),
            "--config",
            cfg.to_str().unwrap(),
            "--cwd",
            repo.to_str().unwrap(),
            "--facets=ui",
            "--require",
            &format!("{obs_id},obs-missing-1"),
            "--format=json",
        ])
        .output()
        .unwrap();
    assert_eq!(ctx_j.status.code(), Some(3), "{ctx_j:?}");
    let cv: Value = serde_json::from_slice(&ctx_j.stdout).unwrap();
    assert_eq!(cv["missing_required"][0]["code"], "MISSING_REQUIRED_RECORD");
    assert!(cv["warnings"].to_string().contains("tiny placeholder (1x1 px)"), "{cv}");
    let atom_sec = cv["sections"].as_array().unwrap().iter().find(|s| s["id"] == obs_id).unwrap();
    assert_eq!(atom_sec["summary"], "Keep blur <= 4px on hero cards");
    assert_eq!(atom_sec["source"], "studio/test");
    assert_eq!(atom_sec["category"], "taste");
    assert_eq!(atom_sec["visual_ref_info"], "PNG 1x1 px, 33 bytes");
    let caps = cv["capabilities"].as_array().unwrap();
    assert_eq!(caps.iter().find(|c| c["id"] == "cap-portable-lint").unwrap()["status"], "PORTABLE_ONLY");
    assert_eq!(caps.iter().find(|c| c["id"] == "cap-local-box").unwrap()["status"], "UNRESOLVED_CAPABILITY");

    let ctx_m = f
        .cli()
        .args([
            "context",
            "--vault",
            vault.to_str().unwrap(),
            "--config",
            cfg.to_str().unwrap(),
            "--cwd",
            repo.to_str().unwrap(),
            "--facets=ui",
            "--format=md",
        ])
        .output()
        .unwrap();
    let md = String::from_utf8_lossy(&ctx_m.stdout);
    assert!(md.contains("- vault: `"), "{md}");
    assert!(md.contains("> **Summary**: Keep blur <= 4px on hero cards"), "{md}");
    assert!(md.contains("source=studio/test"), "{md}");

    // Portable-only capability passes --strict-caps cleanly when local-box is configured.
    fs::write(
        &cfg,
        format!(
            "default_vault = {:?}\n[capabilities.cap-local-box]\nprobe = \"echo ok\"\n",
            vault.to_str().unwrap()
        ),
    )
    .unwrap();
    let sc = f
        .cli()
        .args([
            "context",
            "--config",
            cfg.to_str().unwrap(),
            "--cwd",
            repo.to_str().unwrap(),
            "--probe",
            "--strict-caps",
        ])
        .output()
        .unwrap();
    assert_eq!(sc.status.code(), Some(0), "{sc:?}");

    // Secret rejection names triggering field without leaking secret.
    let fake = format!("ghp_{}", "x".repeat(24));
    let sec = f
        .cli()
        .args([
            "capture",
            "--vault",
            vault.to_str().unwrap(),
            "--category=pitfall",
            "--authority=agent-inferred",
            "--scope=global",
            "--summary",
            "Safe summary",
            "--body",
            &fake,
        ])
        .output()
        .unwrap();
    assert_eq!(sec.status.code(), Some(1));
    let sec_err = String::from_utf8_lossy(&sec.stderr);
    assert!(sec_err.contains("--body") && !sec_err.contains(&fake), "{sec_err}");

    // Prefix-only slug must fail with exit 2 instead of writing `.md`.
    let bad_new = f
        .cli()
        .args(["new", "capability", "cap-", "--vault", vault.to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(bad_new.status.code(), Some(2), "{bad_new:?}");
    let bad_dash = f
        .cli()
        .args(["new", "craft", "-", "--vault", vault.to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(bad_dash.status.code(), Some(2), "{bad_dash:?}");

    // Archived capability must NOT be treated as PORTABLE_ONLY under --strict-caps.
    fs::write(
        vault.join("20-env/portable-lint.md"),
        "---\nid: cap-portable-lint\nkind: capability\nstatus: archived\nsummary: Archived\nread_when: [lint]\nrequires_local: false\n---\n",
    )
    .unwrap();
    let arch = f
        .cli()
        .args([
            "context",
            "--config",
            cfg.to_str().unwrap(),
            "--cwd",
            repo.to_str().unwrap(),
            "--strict-caps",
        ])
        .output()
        .unwrap();
    assert_eq!(arch.status.code(), Some(4), "{arch:?}");

    // WebP VP8L 1x1 placeholder detection.
    let mut webp = b"RIFF\x1a\x00\x00\x00WEBPVP8L\x0d\x00\x00\x00\x2f\x00\x00\x00\x00".to_vec();
    webp.extend_from_slice(&[0u8; 8]);
    let webp_path = vault.join("99-assets/tiny.webp");
    fs::write(&webp_path, webp).unwrap();
    let wi = inspect_visual_asset(&webp_path);
    assert_eq!(wi.format, "WebP");
    assert_eq!((wi.width, wi.height), (Some(1), Some(1)));
    assert!(wi.is_tiny_placeholder());
}

#[test]
fn opt_pass_2_budget_conflicts_dedup_suppression_comments_and_doctor_strict() {
    let f = TempFixture::new();
    let vault = f.0.join("vault");
    let repo = f.0.join("svc");
    let cfg = f.0.join("cfg.toml");
    fs::create_dir_all(&repo).unwrap();
    assert!(f.cli().args(["init", "--target"]).arg(&vault).output().unwrap().status.success());

    // Scaffold portable vs local capabilities, craft, and brief.
    assert!(f.cli().args(["new", "capability", "portable", "--facets", "api", "--read-when", "Calling portable API", "--vault", vault.to_str().unwrap()]).output().unwrap().status.success());
    assert!(f.cli().args(["new", "capability", "localbox", "--requires-local", "--facets", "api", "--read-when", "Using localbox", "--vault", vault.to_str().unwrap()]).output().unwrap().status.success());
    assert!(f.cli().args(["new", "brief", "weekly", "--vault", vault.to_str().unwrap()]).output().unwrap().status.success());
    let portable_md = fs::read_to_string(vault.join("20-env/portable.md")).unwrap();
    assert!(!portable_md.contains("Local Binding Contract"), "{portable_md}");
    let local_md = fs::read_to_string(vault.join("20-env/localbox.md")).unwrap();
    assert!(local_md.contains("Local Binding Contract"), "{local_md}");
    let brief_entry = fs::read_dir(vault.join("50-workbench/briefs")).unwrap().next().unwrap().unwrap();
    let brief_txt = fs::read_to_string(brief_entry.path()).unwrap();
    assert!(!brief_txt.contains("status: pending-review"), "default status should be inferred: {brief_txt}");
    assert!(!brief_txt.contains("kind: brief"), "kind should be inferred from path: {brief_txt}");

    assert!(f
        .cli()
        .args([
            "bind",
            "svc",
            "--vault",
            vault.to_str().unwrap(),
            "--cwd",
            repo.to_str().unwrap(),
            "--cap",
            "cap-portable,cap-localbox",
            "--constraint",
            "Zero GPL deps",
        ])
        .output()
        .unwrap()
        .status
        .success());
    fs::write(&cfg, format!("default_vault = {:?}\n", vault.to_str().unwrap())).unwrap();

    // Doctor --strict-caps exits 4 when unbound local cap exists.
    let doc_strict = f.cli().args(["doctor", "--config", cfg.to_str().unwrap(), "--strict-caps"]).output().unwrap();
    assert_eq!(doc_strict.status.code(), Some(4), "{doc_strict:?}");

    // Capture 1x1 PNG warning at write time + two conflicting atoms.
    let mut png = b"\x89PNG\r\n\x1a\n\x00\x00\x00\x0dIHDR".to_vec();
    png.extend_from_slice(&1u32.to_be_bytes());
    png.extend_from_slice(&1u32.to_be_bytes());
    png.extend_from_slice(&[8, 2, 0, 0, 0, 0, 0, 0, 0]);
    fs::write(vault.join("99-assets/dot.png"), png).unwrap();

    let c1 = f
        .cli()
        .args([
            "capture",
            "--vault",
            vault.to_str().unwrap(),
            "--category=decision",
            "--authority=user-confirmed",
            "--scope=repo:proj-svc",
            "--facets=api",
            "--visual-ref=99-assets/dot.png",
            "--summary",
            "Reject unknown JSON fields with 400",
        ])
        .output()
        .unwrap();
    assert_eq!(c1.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&c1.stderr).contains("tiny placeholder (1x1 px)"), "{c1:?}");

    let c2 = f
        .cli()
        .args([
            "capture",
            "--vault",
            vault.to_str().unwrap(),
            "--category=decision",
            "--authority=agent-inferred",
            "--scope=repo:proj-svc",
            "--facets=api",
            "--summary",
            "Ignore unknown JSON fields for forward compatibility",
        ])
        .output()
        .unwrap();
    assert_eq!(c2.status.code(), Some(0));
    let id1 = String::from_utf8_lossy(&c1.stdout).lines().find_map(|l| l.strip_prefix("engram-ref: ")).unwrap().trim().to_string();

    // Tight budget: conflicts MUST still surface, omitted_by_budget and previews MUST NOT overlap, comments stripped.
    let tight = f
        .cli()
        .args([
            "context",
            "--config",
            cfg.to_str().unwrap(),
            "--cwd",
            repo.to_str().unwrap(),
            "--facets=api",
            "--budget=80",
            "--format=json",
        ])
        .output()
        .unwrap();
    assert_eq!(tight.status.code(), Some(0));
    let tv: Value = serde_json::from_slice(&tight.stdout).unwrap();
    assert!(tv["conflicts"].as_array().unwrap().is_empty(), "{tv}");
    assert!(tv["omitted_by_budget"].to_string().contains("proj-svc"), "{tv}");
    assert_eq!(tv["atom_overflow_count"], 2, "{tv}");
    assert!(tv["previews"].to_string().contains("Reject unknown JSON fields with 400"), "{tv}");
    let omitted_ids: Vec<&str> = tv["omitted_by_budget"].as_array().unwrap().iter().filter_map(|x| x["id"].as_str()).collect();
    let preview_ids: Vec<&str> = tv["previews"].as_array().unwrap().iter().filter_map(|x| x["id"].as_str()).collect();
    for oid in &omitted_ids {
        assert!(!preview_ids.contains(oid), "duplicate {oid} in omitted & previews");
    }

    // MD receipt shows omitted summaries and diagnostics line.
    let tight_md = f
        .cli()
        .args([
            "context",
            "--config",
            cfg.to_str().unwrap(),
            "--cwd",
            repo.to_str().unwrap(),
            "--facets=api",
            "--budget=80",
            "--format=md",
        ])
        .output()
        .unwrap();
    let md = String::from_utf8_lossy(&tight_md.stdout);
    assert!(md.contains("- diagnostics: conflicts="), "{md}");
    assert!(md.contains("inbox_pending="), "{md}");
    assert!(md.contains("Reject unknown JSON fields with 400"), "{md}");

    // HTML comments stripped from scaffolded sections.
    let full = f
        .cli()
        .args([
            "context",
            "--config",
            cfg.to_str().unwrap(),
            "--cwd",
            repo.to_str().unwrap(),
            "--facets=api",
            "--format=json",
        ])
        .output()
        .unwrap();
    assert!(!String::from_utf8_lossy(&full.stdout).contains("<!--"), "comment leaked into context");

    // Suppressed record auditability.
    fs::write(
        vault.join("20-env/portable.md"),
        format!(
            "---\nid: cap-portable\nkind: capability\nsummary: Portable\nread_when: [api]\nfacets: [api]\nrequires_local: false\nincorporates: [{id1}]\nupdated: 2026-12-26\n---\n"
        ),
    )
    .unwrap();
    let sup = f
        .cli()
        .args([
            "context",
            "--config",
            cfg.to_str().unwrap(),
            "--cwd",
            repo.to_str().unwrap(),
            "--facets=api",
            "--require",
            &id1,
            "--format=json",
        ])
        .output()
        .unwrap();
    assert_eq!(sup.status.code(), Some(0));
    let sv: Value = serde_json::from_slice(&sup.stdout).unwrap();
    assert_eq!(sv["suppressed_records"][0]["id"], id1);
    assert_eq!(sv["suppressed_records"][0]["reason"], "incorporated_by: cap-portable");

    // Inline `<!--` prose and 4-backtick code fences MUST NOT be erased!
    fs::write(
        vault.join("10-me/CORE.md"),
        "---\nid: core\nkind: core\nsummary: Core\ncreated: 2026-12-01\nupdated: 2026-12-26\n---\nUse `<!--` to start comments.\nKeep this line!\n````md\n```\n<!-- literal -->\n```\n````\n<!-- standalone scaffold hint -->\nTail line.\n",
    )
    .unwrap();
    let keep = f
        .cli()
        .args(["context", "--config", cfg.to_str().unwrap(), "--cwd", repo.to_str().unwrap(), "--format=md"])
        .output()
        .unwrap();
    let kmd = String::from_utf8_lossy(&keep.stdout);
    assert!(kmd.contains("Keep this line!") && kmd.contains("<!-- literal -->") && kmd.contains("Tail line."), "{kmd}");
    assert!(!kmd.contains("standalone scaffold hint"), "{kmd}");
    assert!(kmd.contains("created=2026-12-01") && kmd.contains("updated=2026-12-26"), "{kmd}");
}

#[test]
fn opt_pass_3_project_flag_bind_update_check_placeholder_and_doctor_portable() {
    let f = TempFixture::new();
    let vault = f.0.join("vault");
    let cfg = f.0.join("cfg.toml");
    assert!(f.cli().args(["init", "--target"]).arg(&vault).output().unwrap().status.success());
    let init_out = f.cli().args(["init", "--target"]).arg(f.0.join("vault2")).output().unwrap();
    assert!(String::from_utf8_lossy(&init_out.stdout).contains("[capabilities.<cap-id>]"));

    assert!(f.cli().args(["new", "capability", "ssh-ops", "--requires-local", "--facets", "infra", "--read-when", "Operating SSH hosts", "--vault", vault.to_str().unwrap()]).output().unwrap().status.success());
    assert!(f.cli().args(["new", "capability", "lint-doc", "--facets", "infra", "--read-when", "Linting docs", "--vault", vault.to_str().unwrap()]).output().unwrap().status.success());
    assert!(f.cli().args(["new", "craft", "dns-runbook", "--facets", "infra", "--read-when", "Debugging DNS", "--vault", vault.to_str().unwrap()]).output().unwrap().status.success());

    // Bind pure type: infra project (no repo / empty match:).
    assert!(f
        .cli()
        .args([
            "bind",
            "homelab",
            "--type",
            "infra",
            "--vault",
            vault.to_str().unwrap(),
            "--cap",
            "cap-ssh-ops,cap-lint-doc",
            "--apply",
            "craft-dns-runbook",
            "--constraint",
            "Never delete kube-system",
        ])
        .output()
        .unwrap()
        .status
        .success());

    // Append custom body prose, then run `bind --update` and confirm bindings + body survive!
    let readme_path = vault.join("40-projects/homelab/README.md");
    let mut txt = fs::read_to_string(&readme_path).unwrap();
    txt.push_str("\nCustom homelab topology notes.\n");
    fs::write(&readme_path, txt).unwrap();

    let upd = f
        .cli()
        .args([
            "bind",
            "homelab",
            "--update",
            "--vault",
            vault.to_str().unwrap(),
            "--constraint",
            "Keep backups offline",
        ])
        .output()
        .unwrap();
    assert_eq!(upd.status.code(), Some(0), "{upd:?}");
    let after_upd = fs::read_to_string(&readme_path).unwrap();
    assert!(after_upd.contains("cap-ssh-ops") && after_upd.contains("craft-dns-runbook"), "{after_upd}");
    assert!(after_upd.contains("Never delete kube-system") && after_upd.contains("Keep backups offline"), "{after_upd}");
    assert!(after_upd.contains("Custom homelab topology notes."), "{after_upd}");

    // `--update` and `--force` together must exit 2.
    let both = f.cli().args(["bind", "homelab", "--update", "--force", "--vault", vault.to_str().unwrap()]).output().unwrap();
    assert_eq!(both.status.code(), Some(2));

    // `--force` overwrite warns loudly about replacing existing bindings/body.
    let forced = f.cli().args(["bind", "homelab", "--force", "--type", "infra", "--vault", vault.to_str().unwrap()]).output().unwrap();
    assert_eq!(forced.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&forced.stderr).contains("prefer --update"), "{forced:?}");
    // Restore for remaining checks.
    fs::write(&readme_path, after_upd).unwrap();

    fs::write(
        &cfg,
        format!(
            "default_vault = {:?}\n[capabilities.cap-ssh-ops]\nprobe = \"echo ok\"\n",
            vault.to_str().unwrap()
        ),
    )
    .unwrap();

    // `--project` resolves pure type: infra cleanly with --probe --strict-caps.
    let ctx_ok = f
        .cli()
        .args([
            "context",
            "--config",
            cfg.to_str().unwrap(),
            "--project",
            "homelab",
            "--facets",
            "infra",
            "--probe",
            "--strict-caps",
            "--format=json",
        ])
        .output()
        .unwrap();
    assert_eq!(ctx_ok.status.code(), Some(0), "{ctx_ok:?}");
    let cv: Value = serde_json::from_slice(&ctx_ok.stdout).unwrap();
    assert_eq!(cv["matched_project"], "proj-homelab");
    assert_eq!(cv["constraints"][0], "Never delete kube-system");

    // MD receipt contains self-contained authority_order line.
    let ctx_md = f
        .cli()
        .args(["context", "--config", cfg.to_str().unwrap(), "--project", "proj-homelab", "--format=md"])
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&ctx_md.stdout).contains("- authority_order: user-confirmed > agent-inferred"));

    // Unknown --project fails closed with exit 2.
    let ctx_miss = f.cli().args(["context", "--config", cfg.to_str().unwrap(), "--project", "ghost"]).output().unwrap();
    assert_eq!(ctx_miss.status.code(), Some(2));

    // `doctor` includes PORTABLE_ONLY capability from project overlay.
    let doc = f.cli().args(["doctor", "--config", cfg.to_str().unwrap(), "--format=json"]).output().unwrap();
    assert_eq!(doc.status.code(), Some(0));
    let dv: Value = serde_json::from_slice(&doc.stdout).unwrap();
    assert!(dv["capabilities"].as_array().unwrap().iter().any(|c| c["id"] == "cap-lint-doc" && c["status"] == "PORTABLE_ONLY"), "{dv}");

    // `check --strict` warns/fails on tiny 1x1 PNG visual_ref.
    let mut png = b"\x89PNG\r\n\x1a\n\x00\x00\x00\x0dIHDR".to_vec();
    png.extend_from_slice(&1u32.to_be_bytes());
    png.extend_from_slice(&1u32.to_be_bytes());
    png.extend_from_slice(&[8, 2, 0, 0, 0, 0, 0, 0, 0]);
    fs::write(vault.join("99-assets/dot.png"), png).unwrap();
    let _ = f.cli().args(["capture", "--vault", vault.to_str().unwrap(), "--category=taste", "--authority=user-confirmed", "--scope=global", "--summary", "Dot test", "--visual-ref", "99-assets/dot.png"]).output().unwrap();
    let chk_strict = f.cli().args(["check", "--strict", "--vault", vault.to_str().unwrap()]).output().unwrap();
    assert_eq!(chk_strict.status.code(), Some(1), "{chk_strict:?}");
    assert!(String::from_utf8_lossy(&chk_strict.stdout).contains("tiny placeholder (1x1 px)"), "{chk_strict:?}");

    // `--update` preserves status/incorporates/id, `--force` replaces malformed overlay, and `proj-` slug lookup works cleanly.
    let upd_src = fs::read_to_string(&readme_path).unwrap();
    let upd_src = upd_src.replacen("---\n", "---\nstatus: paused\nincorporates: [obs-old-1]\n", 1);
    fs::write(&readme_path, upd_src).unwrap();
    assert!(f.cli().args(["bind", "homelab", "--update", "--vault", vault.to_str().unwrap()]).output().unwrap().status.success());
    let preserved = fs::read_to_string(&readme_path).unwrap();
    assert!(preserved.contains("status: paused") && preserved.contains("incorporates: [obs-old-1]"), "{preserved}");

    fs::write(&readme_path, "---\nbad frontmatter\n").unwrap();
    let force_malformed = f.cli().args(["bind", "homelab", "--force", "--type", "infra", "--vault", vault.to_str().unwrap()]).output().unwrap();
    assert_eq!(force_malformed.status.code(), Some(0), "{force_malformed:?}");

    assert!(f.cli().args(["bind", "proj-demo", "--type", "infra", "--vault", vault.to_str().unwrap()]).output().unwrap().status.success());
    let pd = f.cli().args(["context", "--vault", vault.to_str().unwrap(), "--project", "proj-demo", "--format=json"]).output().unwrap();
    assert_eq!(pd.status.code(), Some(0), "{pd:?}");
    let pdv: Value = serde_json::from_slice(&pd.stdout).unwrap();
    assert_eq!(pdv["matched_project"], "proj-proj-demo");
}

#[test]
fn opt_pass_4_readable_slugs_links_conflicts_inbox_and_hollow_checks() {
    let f = TempFixture::new();
    let vault = f.0.join("vault");
    let repo = f.0.join("app");
    let cfg = f.0.join("cfg.toml");
    fs::create_dir_all(&repo).unwrap();
    assert!(f.cli().args(["init", "--target"]).arg(&vault).output().unwrap().status.success());
    fs::write(
        &cfg,
        format!(
            "host = \"dev-mac\"\ndefault_vault = {:?}\n[capabilities.cap-podman]\nprobe = \"echo ok\"\n[capabilities.cap-missing-card]\nprobe = \"echo ok\"\n",
            vault.to_str().unwrap()
        ),
    )
    .unwrap();

    // 1. Disjoint global user-confirmed taste atoms (real Round 4 summaries) MUST yield 0 conflicts!
    let mut taste_ids = Vec::new();
    for (sum, body) in [
        (
            "Prefer flat muted editorial slate palettes with no shadows or neon hues; keep all text pairs >=4.5:1 WCAG AA contrast",
            "Avoid warm cream palettes, neon accents, and heavy shadows. Verify contrast ratios >= 4.5:1.",
        ),
        (
            "Pair status indicators with text labels/symbols ([MATCH]/[DRIFT]/[MISSING]); keep drift deltas neutral and set tabular-nums on .num",
            "Positive drift is still drift, not good. Never rely on red/green hue alone.",
        ),
        (
            "Use BigInt scaled decimals for monetary/ledger arithmetic; never use IEEE-754 floats (parseFloat/Number)",
            "Financial calculations must represent amounts using scaled BigInt minor units.",
        ),
    ] {
        let out = f
            .cli()
            .args([
                "capture", "--config", cfg.to_str().unwrap(),
                "--category=taste", "--authority=user-confirmed", "--scope=global",
                "--facets=ui,review,code", "--summary", sum, "--body", body,
            ])
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(0), "{out:?}");
        let stdout = String::from_utf8_lossy(&out.stdout);
        let id = stdout.lines().find_map(|l| l.strip_prefix("engram-ref: ")).unwrap().trim().to_string();
        let path = stdout.lines().find_map(|l| l.strip_prefix("path: ")).unwrap().trim().to_string();
        // Auto-slugified human-readable filename!
        assert!(path.contains("-taste-") && !path.contains("/obs-"), "expected readable filename: {path}");
        taste_ids.push(id);
    }

    // Pure CJK summary without --slug falls back cleanly to YYYY-MM-DD-pitfall-6char.md and warns on brief body.
    let cjk = f
        .cli()
        .args([
            "capture", "--config", cfg.to_str().unwrap(),
            "--category=pitfall", "--authority=user-confirmed", "--scope=cap:cap-podman",
            "--facets=code,verify", "--summary", "容器挂载权限报错", "--body", "短",
        ])
        .output()
        .unwrap();
    assert_eq!(cjk.status.code(), Some(0), "{cjk:?}");
    let cjk_err = String::from_utf8_lossy(&cjk.stderr);
    assert!(cjk_err.contains("brief or empty body"), "{cjk_err}");
    let cjk_out = String::from_utf8_lossy(&cjk.stdout);
    let cjk_path = cjk_out.lines().find_map(|l| l.strip_prefix("path: ")).unwrap().trim();
    assert!(cjk_path.contains("-pitfall-") && !cjk_path.contains("--"), "{cjk_path}");

    // Unbound context: MUST load cap:cap-podman atom, warn on missing 20-env card, and emit 0 false conflicts!
    let ctx = f
        .cli()
        .args(["context", "--config", cfg.to_str().unwrap(), "--cwd", repo.to_str().unwrap(), "--facets=ui,code,verify", "--format=json"])
        .output()
        .unwrap();
    assert_eq!(ctx.status.code(), Some(0), "{ctx:?}");
    let cv: Value = serde_json::from_slice(&ctx.stdout).unwrap();
    assert_eq!(cv["conflicts"].as_array().unwrap().len(), 0, "false positive conflicts: {cv}");
    let cjk_id = cjk_out.lines().find_map(|l| l.strip_prefix("engram-ref: ")).unwrap().trim();
    assert!(cv["loaded_ids"].to_string().contains(cjk_id), "unbound cap:* atom invisible: {cv}");
    assert!(cv["warnings"].to_string().contains("cap-podman"), "missing 20-env card warning expected: {cv}");

    // Doctor reports undocumented_capabilities + inbox_pending_atoms.
    let doc = f.cli().args(["doctor", "--config", cfg.to_str().unwrap(), "--format=json"]).output().unwrap();
    assert_eq!(doc.status.code(), Some(0), "{doc:?}");
    let dv: Value = serde_json::from_slice(&doc.stdout).unwrap();
    assert_eq!(dv["inbox_pending_atoms"], 4, "{dv}");
    assert!(dv["undocumented_capabilities"].to_string().contains("cap-podman"), "{dv}");
    assert!(dv["undocumented_capabilities"].to_string().contains("cap-missing-card"), "{dv}");

    // Inbox marks (global, taste) READY_TO_DISTILL (3 atoms!).
    let ib = f.cli().args(["inbox", "--config", cfg.to_str().unwrap(), "--format=json"]).output().unwrap();
    assert_eq!(ib.status.code(), Some(0), "{ib:?}");
    let iv: Value = serde_json::from_slice(&ib.stdout).unwrap();
    assert_eq!(iv["inbox_pending_atoms"], 4);
    let taste_group = iv["groups"].as_array().unwrap().iter().find(|g| g["scope"] == "global" && g["category"] == "taste").unwrap();
    assert_eq!(taste_group["ready_to_distill"], true, "{taste_group}");

    // `engram new` creates complete curated docs with --incorporates, --link, and --body.
    let cap_new = f
        .cli()
        .args([
            "new", "capability", "podman", "--requires-local",
            "--config", cfg.to_str().unwrap(),
            "--facets", "code,verify",
            "--read-when", "Running Podman containers",
            "--summary", "Rootless Podman SELinux volume contract",
            "--body", "## Operational Notes\nUse rootless socket with `:Z` on bind mounts.\n",
        ])
        .output()
        .unwrap();
    assert_eq!(cap_new.status.code(), Some(0), "{cap_new:?}");

    let missing_link = f
        .cli()
        .args([
            "capture", "--config", cfg.to_str().unwrap(),
            "--category=taste", "--authority=user-confirmed", "--scope=global",
            "--summary", "Missing link test", "--link", "does-not-exist",
        ])
        .output()
        .unwrap();
    assert_eq!(missing_link.status.code(), Some(1), "{missing_link:?}");

    let linked_atom = f
        .cli()
        .args([
            "capture", "--config", cfg.to_str().unwrap(),
            "--category=env", "--authority=user-confirmed", "--scope=cap:cap-podman",
            "--summary", "Append :Z on Podman bind mounts",
            "--body", "Under SELinux enforcing, missing :Z returns EACCES during container file reads.",
        ])
        .output()
        .unwrap();
    assert_eq!(linked_atom.status.code(), Some(0), "{linked_atom:?}");
    let la_path = String::from_utf8_lossy(&linked_atom.stdout).lines().find_map(|l| l.strip_prefix("path: ")).unwrap().trim().to_string();
    let la_txt = fs::read_to_string(vault.join(&la_path)).unwrap();
    assert!(la_txt.contains("## Related") && la_txt.contains("[cap-podman](../../20-env/podman.md)"), "{la_txt}");

    let inc_csv = taste_ids.join(",");
    let taste_new = f
        .cli()
        .args([
            "new", "taste", "fintech-ui",
            "--config", cfg.to_str().unwrap(),
            "--facets", "ui,review,code",
            "--read-when", "Designing fintech UI",
            "--incorporates", &inc_csv,
            "--link", "cap-podman",
            "--summary", "Editorial slate, AA contrast, non-color status, and exact decimals",
            "--body", "## Principles\n- Flat muted slate palette\n- Exact BigInt arithmetic\n",
        ])
        .output()
        .unwrap();
    assert_eq!(taste_new.status.code(), Some(0), "{taste_new:?}");
    let t_md = fs::read_to_string(vault.join("10-me/taste-fintech-ui.md")).unwrap();
    assert!(t_md.contains("[cap-podman](../20-env/podman.md)"), "{t_md}");

    // `engram bind` creates marked bindings block with relative Markdown links; `--update` preserves prose!
    let bound = f
        .cli()
        .args([
            "bind", "demo-app", "--cwd", repo.to_str().unwrap(),
            "--config", cfg.to_str().unwrap(),
            "--cap", "cap-podman", "--apply", "taste-fintech-ui",
            "--constraint", "Zero floating-point math",
            "--notes", "Initial architecture prose preserved across updates.",
        ])
        .output()
        .unwrap();
    assert_eq!(bound.status.code(), Some(0), "{bound:?}");
    let readme = fs::read_to_string(vault.join("40-projects/demo-app/README.md")).unwrap();
    assert!(readme.contains("<!-- engram:bindings:start -->") && readme.contains("[cap-podman](../../20-env/podman.md)") && readme.contains("[taste-fintech-ui](../../10-me/taste-fintech-ui.md)"), "{readme}");

    let updated = f
        .cli()
        .args([
            "bind", "demo-app", "--update", "--cwd", repo.to_str().unwrap(),
            "--config", cfg.to_str().unwrap(),
            "--cap", "cap-missing-card", "--notes", "Second note appended cleanly.",
        ])
        .output()
        .unwrap();
    assert_eq!(updated.status.code(), Some(0), "{updated:?}");
    let readme2 = fs::read_to_string(vault.join("40-projects/demo-app/README.md")).unwrap();
    assert!(readme2.contains("Initial architecture prose preserved across updates.") && readme2.contains("Second note appended cleanly."), "{readme2}");
    assert!(readme2.contains("no 20-env card yet"), "{readme2}");

    // Missing `20-env/` card for `requires_cap` is caught by `check`; adding the card clears it!
    let chk_missing = f.cli().args(["check", "--strict", "--config", cfg.to_str().unwrap()]).output().unwrap();
    assert_eq!(chk_missing.status.code(), Some(1), "{chk_missing:?}");
    assert!(String::from_utf8_lossy(&chk_missing.stdout).contains("cap-missing-card"), "{chk_missing:?}");
    assert!(f
        .cli()
        .args([
            "new", "capability", "missing-card", "--requires-local",
            "--config", cfg.to_str().unwrap(),
            "--read-when", "Using missing card capability",
            "--summary", "Missing card filled",
            "--body", "Documented host capability contract.\n",
        ])
        .output()
        .unwrap()
        .status
        .success());
    let chk_ok = f.cli().args(["check", "--strict", "--config", cfg.to_str().unwrap()]).output().unwrap();
    assert_eq!(chk_ok.status.code(), Some(0), "{chk_ok:?}");

    fs::write(
        vault.join("30-craft/half-filled.md"),
        "---\nid: craft-half\nkind: craft\nsummary: Half\nread_when: [x]\n---\nReal line.\n<!-- unfilled scaffold -->\n",
    )
    .unwrap();
    let chk_half = f.cli().args(["check", "--strict", "--config", cfg.to_str().unwrap()]).output().unwrap();
    assert_eq!(chk_half.status.code(), Some(1), "{chk_half:?}");
    assert!(String::from_utf8_lossy(&chk_half.stdout).contains("unfilled scaffold comment"), "{chk_half:?}");
    fs::remove_file(vault.join("30-craft/half-filled.md")).unwrap();

    // `engram inbox` reflects the 3 distilled taste atoms cleanly as suppressed.
    let ib2 = f.cli().args(["inbox", "--config", cfg.to_str().unwrap(), "--format=json"]).output().unwrap();
    let iv2: Value = serde_json::from_slice(&ib2.stdout).unwrap();
    assert_eq!(iv2["suppressed_distilled_atoms"], 3, "{iv2}");

    // Codex review regressions (all 8 findings):
    // (a) Short ASCII & CJK opposite-polarity global conflicts caught; two unrelated agent-inferred do NOT conflict.
    let _ = f.cli().args(["capture", "--config", cfg.to_str().unwrap(), "--category=taste", "--authority=user-confirmed", "--scope=global", "--facets=sec", "--summary", "Use TLS on local endpoints", "--body", "Enable TLS for internal RPC."]).output().unwrap();
    let _ = f.cli().args(["capture", "--config", cfg.to_str().unwrap(), "--category=taste", "--authority=user-confirmed", "--scope=global", "--facets=sec", "--summary", "Avoid TLS on loopback mocks", "--body", "Skip TLS on unit test sockets."]).output().unwrap();
    let _ = f.cli().args(["capture", "--config", cfg.to_str().unwrap(), "--category=taste", "--authority=user-confirmed", "--scope=global", "--facets=cjkui", "--summary", "允许阴影效果", "--body", "允许卡片阴影。"]).output().unwrap();
    let _ = f.cli().args(["capture", "--config", cfg.to_str().unwrap(), "--category=taste", "--authority=user-confirmed", "--scope=global", "--facets=cjkui", "--summary", "禁止阴影效果", "--body", "禁止卡片阴影。"]).output().unwrap();
    let _ = f.cli().args(["capture", "--config", cfg.to_str().unwrap(), "--category=decision", "--authority=agent-inferred", "--scope=global", "--facets=misc", "--summary", "Prefer TOML manifests for workspace settings", "--body", "Inferred from repo layout."]).output().unwrap();
    let _ = f.cli().args(["capture", "--config", cfg.to_str().unwrap(), "--category=decision", "--authority=agent-inferred", "--scope=global", "--facets=misc", "--summary", "Keep SQLite migrations strictly forward-only", "--body", "Inferred from schema history."]).output().unwrap();
    let sec_ctx = f.cli().args(["context", "--config", cfg.to_str().unwrap(), "--facets=sec", "--format=json"]).output().unwrap();
    let sec_json: Value = serde_json::from_slice(&sec_ctx.stdout).unwrap();
    assert_eq!(sec_json["conflicts"].as_array().unwrap().len(), 0);
    assert!(sec_json["loaded_ids"].to_string().contains("obs-"), "{sec_json}");
    let cjk_ctx = f.cli().args(["context", "--config", cfg.to_str().unwrap(), "--facets=cjkui", "--format=json"]).output().unwrap();
    assert_eq!(serde_json::from_slice::<Value>(&cjk_ctx.stdout).unwrap()["conflicts"].as_array().unwrap().len(), 0);
    let inf_ctx = f.cli().args(["context", "--config", cfg.to_str().unwrap(), "--facets=misc", "--format=json"]).output().unwrap();
    assert_eq!(serde_json::from_slice::<Value>(&inf_ctx.stdout).unwrap()["conflicts"].as_array().unwrap().len(), 0);

    // (b) Malformed duplicate bindings marker rejected without wiping human prose.
    let proj_readme = vault.join("40-projects/demo-app/README.md");
    let broken_md = format!("{readme2}\n<!-- engram:bindings:start -->\nHuman prose kept!\n");
    fs::write(&proj_readme, &broken_md).unwrap();
    let bad_upd = f.cli().args(["bind", "demo-app", "--update", "--cwd", repo.to_str().unwrap(), "--config", cfg.to_str().unwrap()]).output().unwrap();
    assert_eq!(bad_upd.status.code(), Some(1), "{bad_upd:?}");
    assert_eq!(fs::read_to_string(&proj_readme).unwrap(), broken_md);
    // Markers inside fenced code blocks are ignored safely.
    let fenced_md = format!("{readme2}\n```md\n<!-- engram:bindings:start -->\n```\nHuman fenced note.\n");
    fs::write(&proj_readme, &fenced_md).unwrap();
    let ok_upd = f.cli().args(["bind", "demo-app", "--update", "--cwd", repo.to_str().unwrap(), "--config", cfg.to_str().unwrap()]).output().unwrap();
    assert_eq!(ok_upd.status.code(), Some(0), "{ok_upd:?}");
    assert!(fs::read_to_string(&proj_readme).unwrap().contains("Human fenced note."));

    // (c) Bodyless pitfall with auto-linked ## Related still warns under check --strict; benign HTML comment passes.
    let bodyless = f.cli().args(["capture", "--config", cfg.to_str().unwrap(), "--category=pitfall", "--authority=user-confirmed", "--scope=cap:cap-podman", "--summary", "Empty pitfall with related link"]).output().unwrap();
    assert_eq!(bodyless.status.code(), Some(0));
    let chk_bl = f.cli().args(["check", "--strict", "--config", cfg.to_str().unwrap()]).output().unwrap();
    assert_eq!(chk_bl.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&chk_bl.stdout).contains("pitfall/decision atom has empty body"), "{chk_bl:?}");

    fs::write(vault.join("30-craft/benign-comment.md"), "---\nid: craft-benign\nkind: craft\nsummary: Benign\nread_when: [x]\n---\nReal guidance.\n<!-- reviewed 2026-12-26 -->\n").unwrap();
    let chk_ben = f.cli().args(["check", "--config", cfg.to_str().unwrap(), "--format=json"]).output().unwrap();
    assert!(!String::from_utf8_lossy(&chk_ben.stdout).contains("benign-comment.md"));
    fs::remove_file(vault.join("30-craft/benign-comment.md")).unwrap();

    // (d) Encoded Markdown destination for space/#/( in linked doc path + tainted target summary never copied into link.
    fs::write(vault.join("30-craft/notes (v1) #2.md"), "---\nid: craft-weird\nkind: craft\nsummary: Weird path doc\nread_when: [x]\n---\nContent.\n").unwrap();
    let weird = f.cli().args(["capture", "--config", cfg.to_str().unwrap(), "--category=env", "--authority=user-confirmed", "--scope=global", "--summary", "Link weird filename", "--link", "craft-weird", "--body", "Body text."]).output().unwrap();
    assert_eq!(weird.status.code(), Some(0), "{weird:?}");
    let wp = String::from_utf8_lossy(&weird.stdout).lines().find_map(|l| l.strip_prefix("path: ")).unwrap().trim().to_string();
    assert!(fs::read_to_string(vault.join(&wp)).unwrap().contains("notes%20%28v1%29%20%232.md"));

    let fake_sec = format!("ghp_{}", "q".repeat(24));
    fs::write(vault.join("30-craft/tainted.md"), format!("---\nid: craft-tainted\nkind: craft\nsummary: \"Leak {fake_sec}\"\nread_when: [x]\n---\nBody.\n")).unwrap();
    let ok_pure = f.cli().args(["capture", "--config", cfg.to_str().unwrap(), "--category=env", "--authority=user-confirmed", "--scope=global", "--summary", "Pure link omits target summary", "--link", "craft-tainted", "--body", "Body."]).output().unwrap();
    assert_eq!(ok_pure.status.code(), Some(0), "{ok_pure:?}");
    let lp = String::from_utf8_lossy(&ok_pure.stdout).lines().find_map(|l| l.strip_prefix("path: ")).unwrap().trim().to_string();
    let ltxt = fs::read_to_string(vault.join(&lp)).unwrap();
    assert!(ltxt.contains("[craft-tainted](../../30-craft/tainted.md)") && !ltxt.contains(&fake_sec), "{ltxt}");
    let tainted_path = format!("30-craft/{fake_sec}.md");
    fs::write(vault.join(&tainted_path), "---\nid: craft-tainted-path\nkind: craft\nsummary: Clean\nread_when: [x]\n---\nBody.\n").unwrap();
    let rej_path = f.cli().args(["capture", "--config", cfg.to_str().unwrap(), "--category=env", "--authority=user-confirmed", "--scope=global", "--summary", "Should fail tainted path", "--link", "craft-tainted-path", "--body", "Body."]).output().unwrap();
    assert_eq!(rej_path.status.code(), Some(1));
    assert!(!String::from_utf8_lossy(&rej_path.stderr).contains(&fake_sec));
    fs::remove_file(vault.join("30-craft/tainted.md")).unwrap();
    fs::remove_file(vault.join(&tainted_path)).unwrap();
}

#[test]
fn opt_pass_5_budget_merge_inbox_target_and_cap_scope_conflicts() {
    let f = TempFixture::new();
    let vault = f.0.join("vault");
    let cfg = f.0.join("cfg.toml");
    assert!(f.cli().args(["init", "--target"]).arg(&vault).output().unwrap().status.success());
    fs::write(
        &cfg,
        format!(
            "host = \"bench\"\ndefault_vault = {:?}\n[capabilities.cap-usb-serial-bridge]\nprobe = \"echo ok\"\n",
            vault.to_str().unwrap()
        ),
    )
    .unwrap();

    // 1. Default budget is 28000 and tight budget emits explicit rerun warning.
    let big_body = "x".repeat(500);
    assert!(f
        .cli()
        .args(["new", "craft", "db-triage", "--config", cfg.to_str().unwrap(), "--facets", "db,code", "--read-when", "Triaging DB failures", "--summary", "DB triage playbook", "--body", &big_body])
        .output()
        .unwrap()
        .status
        .success());
    let def_ctx = f.cli().args(["context", "--config", cfg.to_str().unwrap(), "--facets=db", "--format=json"]).output().unwrap();
    assert_eq!(serde_json::from_slice::<Value>(&def_ctx.stdout).unwrap()["budget_chars"], 28000);
    assert!(f
        .cli()
        .args(["capture", "--config", cfg.to_str().unwrap(), "--category=decision", "--authority=user-confirmed", "--scope=global", "--facets=db", "--summary", "Keep DB schema migrations strictly forward-only", "--body", &big_body])
        .output()
        .unwrap()
        .status
        .success());
    let tight_ctx = f.cli().args(["context", "--config", cfg.to_str().unwrap(), "--facets=db", "--require", "craft-db-triage", "--budget=50", "--format=json"]).output().unwrap();
    let tv: Value = serde_json::from_slice(&tight_ctx.stdout).unwrap();
    assert!(tv["warnings"].to_string().contains("rerun with --budget"), "{tv}");

    // 2. `inbox` does NOT suggest 20-env capability card for global/pitfall.
    assert!(f
        .cli()
        .args(["new", "capability", "usb-serial-bridge", "--requires-local", "--config", cfg.to_str().unwrap(), "--facets", "serial,code", "--read-when", "Using USB serial bridge", "--summary", "USB serial bridge", "--body", "Local bridge setup notes."])
        .output()
        .unwrap()
        .status
        .success());
    let cap_out = f
        .cli()
        .args(["capture", "--config", cfg.to_str().unwrap(), "--category=pitfall", "--authority=user-confirmed", "--scope=global", "--facets=serial,code", "--summary", "CRC endianness trap on serial frames", "--body", "Symptom: valid frames fail CRC. Root cause: >H vs <H mismatch. Fix: explicit struct format."])
        .output()
        .unwrap();
    let obs_id = String::from_utf8_lossy(&cap_out.stdout).lines().find_map(|l| l.strip_prefix("engram-ref: ")).unwrap().trim().to_string();
    let ib = f.cli().args(["inbox", "--config", cfg.to_str().unwrap(), "--format=json"]).output().unwrap();
    let iv: Value = serde_json::from_slice(&ib.stdout).unwrap();
    let gp = iv["groups"].as_array().unwrap().iter().find(|g| g["scope"] == "global" && g["category"] == "pitfall").unwrap();
    assert!(!gp["existing_targets"].as_array().unwrap().iter().any(|t| t["kind"] == "capability"), "should not suggest capability card for global pitfall: {gp}");

    // 3. `engram merge` preserves prose/frontmatter, inserts --append BEFORE trailing ## Related, encodes --link, blocks secret & symlink.
    let craft_path = vault.join("30-craft/db-triage.md");
    let orig = fs::read_to_string(&craft_path).unwrap();
    fs::write(&craft_path, format!("{orig}\nHuman paragraph kept.\n\n## Related\n- [existing](../20-env/usb-serial-bridge.md)\n")).unwrap();
    let merged = f
        .cli()
        .args([
            "merge", "craft-db-triage", "--config", cfg.to_str().unwrap(),
            "--facets", "serial", "--incorporates", &obs_id,
            "--link", "cap-usb-serial-bridge",
            "--append", "## Extra Check\nVerify CRC byte order first.",
        ])
        .output()
        .unwrap();
    assert_eq!(merged.status.code(), Some(0), "{merged:?}");
    let after = fs::read_to_string(&craft_path).unwrap();
    let idx_extra = after.find("## Extra Check").unwrap();
    let idx_rel = after.find("## Related").unwrap();
    assert!(idx_extra < idx_rel, "append should insert before trailing ## Related: {after}");
    assert!(after.contains("Human paragraph kept.") && after.contains(&obs_id) && after.contains("existing"), "{after}");

    let fake = format!("ghp_{}", "m".repeat(24));
    let bad_merge = f.cli().args(["merge", "craft-db-triage", "--config", cfg.to_str().unwrap(), "--append", &fake]).output().unwrap();
    assert_eq!(bad_merge.status.code(), Some(1));
    assert!(!String::from_utf8_lossy(&bad_merge.stderr).contains(&fake));

    let miss_merge = f.cli().args(["merge", "craft-nope", "--config", cfg.to_str().unwrap()]).output().unwrap();
    assert_eq!(miss_merge.status.code(), Some(1));

    // 4. `cap:cap-usb-serial-bridge` complementary notes do NOT false-conflict; opposing parameter rules DO conflict!
    let _ = f.cli().args(["capture", "--config", cfg.to_str().unwrap(), "--category=env", "--authority=user-confirmed", "--scope=cap:cap-usb-serial-bridge", "--facets=env,serial", "--summary", "Live ESP32 USB serial testing runs on lab-mac only; home-mac has no ESP32 USB bridge attached", "--body", "Host availability note."]).output().unwrap();
    let _ = f.cli().args(["capture", "--config", cfg.to_str().unwrap(), "--category=env", "--authority=user-confirmed", "--scope=cap:cap-usb-serial-bridge", "--facets=env,serial", "--summary", "USB hub reconnects shift OS serial port numbers on lab-mac; match by stable device hint/serial pattern at 115200 baud, never hardcode port index", "--body", "Device hint note."]).output().unwrap();
    let cc = f.cli().args(["context", "--config", cfg.to_str().unwrap(), "--facets=env,serial", "--format=json"]).output().unwrap();
    assert_eq!(serde_json::from_slice::<Value>(&cc.stdout).unwrap()["conflicts"].as_array().unwrap().len(), 0);

    let _ = f.cli().args(["capture", "--config", cfg.to_str().unwrap(), "--category=env", "--authority=user-confirmed", "--scope=cap:cap-usb-serial-bridge", "--facets=baud", "--summary", "Use 115200 baud default", "--body", "Default rate."]).output().unwrap();
    let _ = f.cli().args(["capture", "--config", cfg.to_str().unwrap(), "--category=env", "--authority=user-confirmed", "--scope=cap:cap-usb-serial-bridge", "--facets=baud", "--summary", "Avoid 115200 baud on noisy hubs", "--body", "Rate conflict."]).output().unwrap();
    let cc2 = f.cli().args(["context", "--config", cfg.to_str().unwrap(), "--facets=baud", "--format=json"]).output().unwrap();
    assert_eq!(serde_json::from_slice::<Value>(&cc2.stdout).unwrap()["conflicts"].as_array().unwrap().len(), 0);

    // Codex review regressions (all 8 findings):
    // (a) Scope-word opposing rule ("Enable Docker" vs "Disable Docker" under cap:cap-docker) MUST still conflict.
    let _ = f.cli().args(["capture", "--config", cfg.to_str().unwrap(), "--category=env", "--authority=user-confirmed", "--scope=cap:cap-docker", "--facets=dock", "--summary", "Enable Docker buildkit cache", "--body", "Use buildkit."]).output().unwrap();
    let _ = f.cli().args(["capture", "--config", cfg.to_str().unwrap(), "--category=env", "--authority=user-confirmed", "--scope=cap:cap-docker", "--facets=dock", "--summary", "Disable Docker buildkit cache", "--body", "Avoid buildkit."]).output().unwrap();
    let _ = f.cli().args(["capture", "--config", cfg.to_str().unwrap(), "--category=env", "--authority=user-confirmed", "--scope=cap:cap-docker", "--facets=dock2", "--summary", "Enable Docker", "--body", "Enable."]).output().unwrap();
    let _ = f.cli().args(["capture", "--config", cfg.to_str().unwrap(), "--category=env", "--authority=user-confirmed", "--scope=cap:cap-docker", "--facets=dock2", "--summary", "Disable Docker", "--body", "Disable."]).output().unwrap();
    let mut cfg_txt = fs::read_to_string(&cfg).unwrap();
    cfg_txt.push_str("[capabilities.cap-docker]\nprobe = \"echo ok\"\n");
    fs::write(&cfg, cfg_txt).unwrap();
    let dc = f.cli().args(["context", "--config", cfg.to_str().unwrap(), "--facets=dock2", "--format=json"]).output().unwrap();
    assert_eq!(serde_json::from_slice::<Value>(&dc.stdout).unwrap()["conflicts"].as_array().unwrap().len(), 0);

    // (b) `engram merge` preserves 0600 permissions, quoted `created`, rejects atom/suppressed/open-fence, ignores indented heading, and exact-matches link dests.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let priv_note = vault.join("30-craft/private-note.md");
        fs::write(
            &priv_note,
            "---\nid: craft-priv\nkind: craft\nsummary: Private note\nread_when: [priv]\ncreated: \"2026-12-26 # imported\"\n---\nBody.\n    ## Related\nSee `../20-env/usb-serial-bridge.md.bak`.\n",
        )
        .unwrap();
        fs::set_permissions(&priv_note, fs::Permissions::from_mode(0o600)).unwrap();
        let m_priv = f.cli().args(["merge", "craft-priv", "--config", cfg.to_str().unwrap(), "--append", "Appended after indented block.", "--link", "cap-usb-serial-bridge"]).output().unwrap();
        assert_eq!(m_priv.status.code(), Some(0), "{m_priv:?}");
        let mode = fs::metadata(&priv_note).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600, "merge weakened permissions to {mode:o}");
        let ptxt = fs::read_to_string(&priv_note).unwrap();
        assert!(ptxt.contains("created: \"2026-12-26 # imported\""), "{ptxt}");
        assert!(ptxt.contains("## Related\n- [cap-usb-serial-bridge](../20-env/usb-serial-bridge.md)"), "{ptxt}");
        assert!(ptxt.find("    ## Related").unwrap() < ptxt.find("Appended after indented block.").unwrap(), "{ptxt}");
    }

    // Reject unclosed fence and atom target.
    fs::write(vault.join("30-craft/open-fence.md"), "---\nid: craft-open\nkind: craft\nsummary: Open\nread_when: [x]\n---\n```sh\necho hi\n").unwrap();
    let bad_fence = f.cli().args(["merge", "craft-open", "--config", cfg.to_str().unwrap(), "--append", "Nope"]).output().unwrap();
    assert_eq!(bad_fence.status.code(), Some(1));
    let bad_atom = f.cli().args(["merge", &obs_id, "--config", cfg.to_str().unwrap(), "--append", "Nope"]).output().unwrap();
    assert_eq!(bad_atom.status.code(), Some(1));

    // Suggested budget accounts for omitted document cost when explicitly required.
    let huge_body = "y".repeat(6000);
    let huge_cap = f.cli().args(["capture", "--config", cfg.to_str().unwrap(), "--category=decision", "--authority=user-confirmed", "--scope=global", "--facets=huge", "--summary", "Huge decision", "--body", &huge_body]).output().unwrap();
    assert!(huge_cap.status.success(), "{huge_cap:?}");
    let huge_id = String::from_utf8_lossy(&huge_cap.stdout).lines().find_map(|l| l.strip_prefix("engram-ref: ")).unwrap().trim().to_string();
    let huge_ctx = f.cli().args(["context", "--config", cfg.to_str().unwrap(), "--facets=huge", "--require", &huge_id, "--budget=100", "--format=json"]).output().unwrap();
    let hv: Value = serde_json::from_slice(&huge_ctx.stdout).unwrap();
    assert!(hv["warnings"].to_string().contains("need ~6"), "{hv}");
}

#[test]
fn opt_pass_6_bind_summary_validation() {
    let f = TempFixture::new();
    let vault = f.0.join("vault");
    assert!(f.cli().args(["init", "--target"]).arg(&vault).output().unwrap().status.success());

    let too_long = "s".repeat(101);
    let out_long = f
        .cli()
        .args(["bind", "long-sum", "--type", "infra", "--vault", vault.to_str().unwrap(), "--summary", &too_long])
        .output()
        .unwrap();
    assert_eq!(out_long.status.code(), Some(2), "{out_long:?}");
    assert!(!vault.join("40-projects/long-sum/README.md").exists());

    let out_nl = f
        .cli()
        .args(["bind", "nl-sum", "--type", "infra", "--vault", vault.to_str().unwrap(), "--summary", "line1\nline2"])
        .output()
        .unwrap();
    assert_eq!(out_nl.status.code(), Some(2), "{out_nl:?}");
    assert!(!vault.join("40-projects/nl-sum/README.md").exists());

    let exact_100 = "a".repeat(100);
    let out_ok = f
        .cli()
        .args(["bind", "ok-sum", "--type", "infra", "--vault", vault.to_str().unwrap(), "--summary", &exact_100])
        .output()
        .unwrap();
    assert_eq!(out_ok.status.code(), Some(0), "{out_ok:?}");
    let chk = f.cli().args(["check", "--strict", "--vault", vault.to_str().unwrap()]).output().unwrap();
    assert_eq!(chk.status.code(), Some(0), "{chk:?}");
}

#[test]
fn opt_pass_7_document_language_convention_and_localized_related_headings() {
    let f = TempFixture::new();
    let vault = f.0.join("vault-tbd");
    let cfg = f.0.join("cfg.toml");
    assert!(f.cli().args(["init", "--target"]).arg(&vault).output().unwrap().status.success());
    fs::write(
        &cfg,
        format!("host = \"lang-host\"\ndefault_vault = {:?}\n", vault.to_str().unwrap()),
    )
    .unwrap();

    // 1. Default init writes TBD in AGENTS.md; check --strict passes 0/0, while context/doctor flag UNCONFIGURED.
    let agents_tbd = fs::read_to_string(vault.join("AGENTS.md")).unwrap();
    assert!(agents_tbd.contains("## Document Language"));
    assert!(agents_tbd.contains("- **Global vault language**: TBD"));
    let chk = f.cli().args(["check", "--strict", "--config", cfg.to_str().unwrap()]).output().unwrap();
    assert_eq!(chk.status.code(), Some(0), "{chk:?}");
    let ctx = f.cli().args(["context", "--config", cfg.to_str().unwrap(), "--format=json"]).output().unwrap();
    let cv: Value = serde_json::from_slice(&ctx.stdout).unwrap();
    assert!(cv["global_doc_language"].is_null(), "{cv}");
    assert!(cv["warnings"].to_string().contains("not yet confirmed in AGENTS.md"), "{cv}");
    let doc = f.cli().args(["doctor", "--config", cfg.to_str().unwrap(), "--format=json"]).output().unwrap();
    let dv: Value = serde_json::from_slice(&doc.stdout).unwrap();
    assert!(dv["global_doc_language"].is_null(), "{dv}");

    // 2. Placeholder values rejected by init --lang and bind --doc-lang (exit 2).
    let bad_vault = f.0.join("vault-bad");
    for bad in ["TBD", "unconfigured", "unset", "none", "line1\nline2"] {
        let out = f.cli().args(["init", "--target", bad_vault.to_str().unwrap(), "--lang", bad]).output().unwrap();
        assert_eq!(out.status.code(), Some(2), "expected exit 2 for --lang {bad}: {out:?}");
    }
    let too_long = "语".repeat(65);
    assert_eq!(
        f.cli().args(["init", "--target", bad_vault.to_str().unwrap(), "--lang", &too_long]).output().unwrap().status.code(),
        Some(2)
    );
    assert_eq!(
        f.cli().args(["bind", "bad-lang", "--type", "infra", "--config", cfg.to_str().unwrap(), "--doc-lang", "TBD"]).output().unwrap().status.code(),
        Some(2)
    );

    // 3. init --lang "中文" clears UNCONFIGURED warning immediately.
    let zh_vault = f.0.join("vault-zh");
    let zh_cfg = f.0.join("cfg-zh.toml");
    assert!(f.cli().args(["init", "--target", zh_vault.to_str().unwrap(), "--lang", "中文"]).output().unwrap().status.success());
    fs::write(&zh_cfg, format!("host = \"zh-host\"\ndefault_vault = {:?}\n", zh_vault.to_str().unwrap())).unwrap();
    let zctx: Value = serde_json::from_slice(
        &f.cli().args(["context", "--config", zh_cfg.to_str().unwrap(), "--format=json"]).output().unwrap().stdout,
    )
    .unwrap();
    assert_eq!(zctx["global_doc_language"], "中文");
    assert!(!zctx["warnings"].to_string().contains("not yet confirmed in AGENTS.md"), "{zctx}");
    let zdoc: Value = serde_json::from_slice(
        &f.cli().args(["doctor", "--config", zh_cfg.to_str().unwrap(), "--format=json"]).output().unwrap().stdout,
    )
    .unwrap();
    assert_eq!(zdoc["global_doc_language"], "中文");

    // 4. Fenced example in AGENTS.md is ignored, while replacing TBD line takes effect.
    let with_fence = format!("{agents_tbd}\n```md\n- **Global vault language**: French\n```\n");
    fs::write(vault.join("AGENTS.md"), &with_fence).unwrap();
    let fctx: Value = serde_json::from_slice(
        &f.cli().args(["context", "--config", cfg.to_str().unwrap(), "--format=json"]).output().unwrap().stdout,
    )
    .unwrap();
    assert!(fctx["global_doc_language"].is_null(), "fenced line must be ignored: {fctx}");
    let replaced = with_fence.replace(
        "TBD (confirm with the user after installing engram and before writing the first global vault note, then replace TBD here with the agreed language, e.g., 中文 or English).",
        "中文",
    );
    fs::write(vault.join("AGENTS.md"), replaced).unwrap();
    let rctx: Value = serde_json::from_slice(
        &f.cli().args(["context", "--config", cfg.to_str().unwrap(), "--format=json"]).output().unwrap().stdout,
    )
    .unwrap();
    assert_eq!(rctx["global_doc_language"], "中文");

    // 5. bind without --doc-lang triggers project language warning; --doc-lang sets it; --update preserves/overrides it.
    assert!(f.cli().args(["bind", "demo-app", "--type", "infra", "--config", cfg.to_str().unwrap(), "--summary", "Demo overlay"]).output().unwrap().status.success());
    let pctx: Value = serde_json::from_slice(
        &f.cli().args(["context", "--config", cfg.to_str().unwrap(), "--project", "demo-app", "--format=json"]).output().unwrap().stdout,
    )
    .unwrap();
    assert!(pctx["project_doc_language"].is_null(), "{pctx}");
    assert!(pctx["warnings"].to_string().contains("no confirmed doc_language yet"), "{pctx}");

    assert!(f.cli().args(["bind", "demo-app", "--update", "--config", cfg.to_str().unwrap(), "--doc-lang", "中文"]).output().unwrap().status.success());
    let pctx2: Value = serde_json::from_slice(
        &f.cli().args(["context", "--config", cfg.to_str().unwrap(), "--project", "demo-app", "--format=json"]).output().unwrap().stdout,
    )
    .unwrap();
    assert_eq!(pctx2["project_doc_language"], "中文");
    assert!(!pctx2["warnings"].to_string().contains("no confirmed doc_language yet"), "{pctx2}");

    // Preserved when --update omits --doc-lang.
    assert!(f.cli().args(["bind", "demo-app", "--update", "--config", cfg.to_str().unwrap(), "--constraint", "Keep logs plain"]).output().unwrap().status.success());
    let md_after = fs::read_to_string(vault.join("40-projects/demo-app/README.md")).unwrap();
    assert!(md_after.contains("doc_language: 中文"), "{md_after}");

    // Overridden when --update passes new --doc-lang.
    assert!(f.cli().args(["bind", "demo-app", "--update", "--config", cfg.to_str().unwrap(), "--doc-lang", "English"]).output().unwrap().status.success());
    let md_en = fs::read_to_string(vault.join("40-projects/demo-app/README.md")).unwrap();
    assert!(md_en.contains("doc_language: English"), "{md_en}");

    // 6. Invalid doc_language rejected by check.
    fs::create_dir_all(vault.join("40-projects/bad-doc")).unwrap();
    fs::write(
        vault.join("40-projects/bad-doc/README.md"),
        format!("---\nid: proj-bad-doc\nkind: project\ntype: infra\nstatus: active\ndoc_language: \"{}\"\nsummary: Bad lang\n---\n# bad-doc\n", "a".repeat(65)),
    )
    .unwrap();
    let bad_chk = f.cli().args(["check", "--config", cfg.to_str().unwrap()]).output().unwrap();
    assert_eq!(bad_chk.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&bad_chk.stdout).contains("doc_language"), "{bad_chk:?}");
    fs::remove_dir_all(vault.join("40-projects/bad-doc")).unwrap();

    // 7. Localized Chinese ## 相关笔记 handled cleanly by check (hollow detection) and merge (insertion before tail).
    assert!(f.cli().args(["new", "capability", "local-db", "--config", cfg.to_str().unwrap(), "--facets", "db", "--read-when", "本地测试数据库", "--summary", "本地数据库指南", "--body", "用于本地测试。"]).output().unwrap().status.success());
    let hollow_zh = vault.join("30-craft/hollow-zh.md");
    fs::write(
        &hollow_zh,
        "---\nid: craft-hollow-zh\nkind: craft\nsummary: 空笔记测试\nread_when: [test]\n---\n# 空笔记\n\n## 相关笔记\n- [local-db](../20-env/local-db.md)\n",
    )
    .unwrap();
    let hchk = f.cli().args(["check", "--strict", "--config", cfg.to_str().unwrap()]).output().unwrap();
    assert_eq!(hchk.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&hchk.stdout).contains("hollow curated note"), "{hchk:?}");

    let merged = f
        .cli()
        .args(["merge", "craft-hollow-zh", "--config", cfg.to_str().unwrap(), "--append", "## 排查步骤\n先确认服务端口。"])
        .output()
        .unwrap();
    assert_eq!(merged.status.code(), Some(0), "{merged:?}");
    let mtxt = fs::read_to_string(&hollow_zh).unwrap();
    assert!(mtxt.find("## 排查步骤").unwrap() < mtxt.find("## 相关笔记").unwrap(), "{mtxt}");
    let hchk2 = f.cli().args(["check", "--strict", "--config", cfg.to_str().unwrap()]).output().unwrap();
    assert_eq!(hchk2.status.code(), Some(0), "{hchk2:?}");

    // 8. Cross-review regressions:
    // (a) Empty/placeholder doc_language rejected by check and ignored by context/bind --update.
    fs::create_dir_all(vault.join("40-projects/empty-lang")).unwrap();
    fs::write(
        vault.join("40-projects/empty-lang/README.md"),
        "---\nid: proj-empty-lang\nkind: project\ntype: infra\nstatus: active\ndoc_language: \"\"\nsummary: Empty lang\n---\n# empty-lang\n",
    )
    .unwrap();
    let echk = f.cli().args(["check", "--config", cfg.to_str().unwrap()]).output().unwrap();
    assert_eq!(echk.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&echk.stdout).contains("doc_language"), "{echk:?}");
    fs::remove_dir_all(vault.join("40-projects/empty-lang")).unwrap();

    fs::create_dir_all(vault.join("40-projects/tbd-proj")).unwrap();
    fs::write(
        vault.join("40-projects/tbd-proj/README.md"),
        "---\nid: proj-tbd-proj\nkind: project\ntype: infra\nstatus: active\ndoc_language: \"TBD (later)\"\nsummary: TBD lang\n---\n# tbd-proj\n",
    )
    .unwrap();
    let tchk = f.cli().args(["check", "--config", cfg.to_str().unwrap()]).output().unwrap();
    assert_eq!(tchk.status.code(), Some(1));
    let tctx: Value = serde_json::from_slice(
        &f.cli().args(["context", "--config", cfg.to_str().unwrap(), "--project", "tbd-proj", "--format=json"]).output().unwrap().stdout,
    )
    .unwrap();
    assert!(tctx["project_doc_language"].is_null(), "{tctx}");
    assert!(tctx["warnings"].to_string().contains("no confirmed doc_language yet"), "{tctx}");
    fs::remove_dir_all(vault.join("40-projects/tbd-proj")).unwrap();

    // (b) Commented, indented, and out-of-section Global vault language lines are ignored.
    let tricky_agents = format!(
        "# Vault\n\n- **Global vault language**: OutsideSection\n\n## Document Language\n\n<!--\n- **Global vault language**: InComment\n-->\n    - **Global vault language**: Indented\n- **Global vault language**: TBD (confirm first)\n\n## Hard Boundaries\n\n- **Global vault language**: LaterSection\n"
    );
    fs::write(vault.join("AGENTS.md"), tricky_agents).unwrap();
    let tricky_ctx: Value = serde_json::from_slice(
        &f.cli().args(["context", "--config", cfg.to_str().unwrap(), "--format=json"]).output().unwrap().stdout,
    )
    .unwrap();
    assert!(tricky_ctx["global_doc_language"].is_null(), "{tricky_ctx}");

    // (c) Secret placed in Global vault language is never echoed by doctor/context.
    let fake_tok = format!("ghp_{}", "s".repeat(24));
    let sec_agents = format!(
        "# Vault\n\n## Document Language\n\n- **Global vault language**: {fake_tok}\n"
    );
    fs::write(vault.join("AGENTS.md"), sec_agents).unwrap();
    let sec_doc = f.cli().args(["doctor", "--config", cfg.to_str().unwrap(), "--format=json"]).output().unwrap();
    assert_eq!(sec_doc.status.code(), Some(1));
    assert!(!String::from_utf8_lossy(&sec_doc.stdout).contains(&fake_tok));
    let sec_ctx = f.cli().args(["context", "--config", cfg.to_str().unwrap(), "--format=json"]).output().unwrap();
    assert!(!String::from_utf8_lossy(&sec_ctx.stdout).contains(&fake_tok));
}

#[test]
fn opt_pass_8_distillation_recall_core_canonical_and_bind_i18n() {
    let f = TempFixture::new();
    let vault = f.0.join("vault");
    let cfg = f.0.join("cfg.toml");
    let unbound = f.0.join("new-app");
    fs::create_dir_all(&unbound).unwrap();
    assert!(f.cli().args(["init", "--target", vault.to_str().unwrap(), "--lang", "中文"]).output().unwrap().status.success());
    fs::write(&cfg, format!("host = \"h8\"\ndefault_vault = {:?}\n", vault.to_str().unwrap())).unwrap();

    // 1. `engram new core profile` normalizes to 10-me/CORE.md (id: core).
    let nc = f.cli().args(["new", "core", "profile", "--config", cfg.to_str().unwrap(), "--summary", "核心偏好", "--body", "默认用中文沟通并保持简洁。"]).output().unwrap();
    assert_eq!(nc.status.code(), Some(0), "{nc:?}");
    assert!(vault.join("10-me/CORE.md").is_file());
    assert!(!vault.join("10-me/profile.md").exists());
    let core_txt = fs::read_to_string(vault.join("10-me/CORE.md")).unwrap();
    assert!(!core_txt.contains("id: core\n"), "canonical id should be inferred: {core_txt}");
    assert!(!core_txt.contains("kind: core\n"), "canonical kind should be inferred: {core_txt}");
    let core_ctx: Value = serde_json::from_slice(
        &f.cli().args(["context", "--config", cfg.to_str().unwrap(), "--format=json"]).output().unwrap().stdout,
    )
    .unwrap();
    assert!(core_ctx["loaded_ids"].to_string().contains("\"core\""), "{core_ctx}");

    // Non-canonical and duplicate active core trigger check warnings.
    fs::write(vault.join("10-me/extra-core.md"), "---\nid: core-extra\nkind: core\nsummary: 额外核心\n---\n内容。\n").unwrap();
    let chk_dup = f.cli().args(["check", "--strict", "--config", cfg.to_str().unwrap()]).output().unwrap();
    assert_eq!(chk_dup.status.code(), Some(1));
    let dup_out = String::from_utf8_lossy(&chk_dup.stdout);
    assert!(dup_out.contains("should live at '10-me/CORE.md'"), "{dup_out}");
    assert!(dup_out.contains("multiple active core docs"), "{dup_out}");
    fs::remove_file(vault.join("10-me/extra-core.md")).unwrap();

    // 2. Facet-matched taste auto-loads in an unbound directory, keeping incorporated atom suppressed cleanly.
    let c_taste = f.cli().args(["capture", "--config", cfg.to_str().unwrap(), "--category=taste", "--authority=user-confirmed", "--scope=global", "--facets=ui", "--summary", "下载后提示请到下载里看看", "--body", "避免冒称已存好。"]).output().unwrap();
    let taste_atom = String::from_utf8_lossy(&c_taste.stdout).lines().find_map(|l| l.strip_prefix("engram-ref: ")).unwrap().trim().to_string();
    let nt = f.cli().args(["new", "taste", "quiet-ui", "--config", cfg.to_str().unwrap(), "--facets", "ui", "--read-when", "界面设计与评审", "--incorporates", &taste_atom, "--summary", "安静旧画册界面", "--body", "下载按钮点完提示请到下载里看看。"]).output().unwrap();
    assert_eq!(nt.status.code(), Some(0), "{nt:?}");

    // Global atom incorporated ONLY by an out-of-scope project MUST NOT be suppressed.
    let c_proj_own = f.cli().args(["capture", "--config", cfg.to_str().unwrap(), "--category=feedback", "--authority=user-confirmed", "--scope=global", "--facets=ui", "--summary", "表单出错紧挨输入框提示", "--body", "直接给出可试示例值。"]).output().unwrap();
    let out_atom = String::from_utf8_lossy(&c_proj_own.stdout).lines().find_map(|l| l.strip_prefix("engram-ref: ")).unwrap().trim().to_string();
    fs::create_dir_all(vault.join("40-projects/other-app")).unwrap();
    fs::write(
        vault.join("40-projects/other-app/README.md"),
        format!("---\nid: proj-other-app\nkind: project\ntype: infra\nstatus: active\ndoc_language: 中文\nincorporates: [{out_atom}]\nsummary: 其他项目\n---\n# other-app\n"),
    )
    .unwrap();

    // Unbound new directory with --facets ui surfaces taste-quiet-ui in L1 (with read_when), suppresses taste_atom, and keeps out_atom in L0.
    let ctx: Value = serde_json::from_slice(
        &f.cli().args(["context", "--config", cfg.to_str().unwrap(), "--cwd", unbound.to_str().unwrap(), "--facets", "ui", "--format=json"]).output().unwrap().stdout,
    )
    .unwrap();
    let loaded = ctx["loaded_ids"].to_string();
    assert!(!loaded.contains("taste-quiet-ui"), "taste routes in L1 instead of eager L0: {ctx}");
    assert!(ctx["previews"].to_string().contains("taste-quiet-ui") && ctx["previews"].to_string().contains("界面设计与评审"), "{ctx}");
    assert!(loaded.contains(&out_atom), "atom owned only by out-of-scope project must stay loaded: {ctx}");
    assert!(!loaded.contains(&taste_atom), "atom owned by L1 taste should stay suppressed: {ctx}");
    assert!(ctx["warnings"].to_string().contains("keeping raw atom in context"), "{ctx}");

    // Incorporated by an active craft doc (not yet matched) surfaces craft doc in L1 and suppresses raw atom.
    let c_craft = f.cli().args(["capture", "--config", cfg.to_str().unwrap(), "--category=decision", "--authority=user-confirmed", "--scope=global", "--facets=cli", "--summary", "导出纯文字 txt", "--body", "方便双击阅读。"]).output().unwrap();
    let craft_atom = String::from_utf8_lossy(&c_craft.stdout).lines().find_map(|l| l.strip_prefix("engram-ref: ")).unwrap().trim().to_string();
    assert!(f.cli().args(["new", "craft", "local-export", "--config", cfg.to_str().unwrap(), "--facets", "export", "--read-when", "导出纯文字报告", "--incorporates", &craft_atom, "--summary", "本地导出准则", "--body", "优先导出中文 txt。"]).output().unwrap().status.success());
    let ctx_cli: Value = serde_json::from_slice(
        &f.cli().args(["context", "--config", cfg.to_str().unwrap(), "--cwd", unbound.to_str().unwrap(), "--facets", "cli", "--format=json"]).output().unwrap().stdout,
    )
    .unwrap();
    assert!(ctx_cli["previews"].to_string().contains("craft-local-export"), "{ctx_cli}");
    assert!(!ctx_cli["loaded_ids"].to_string().contains(&craft_atom), "{ctx_cli}");

    // 3. `bind --doc-lang 中文` renders Chinese headings and skips extra ## Notes when --notes starts with ##.
    assert!(f.cli().args(["new", "capability", "local-py", "--config", cfg.to_str().unwrap(), "--facets", "code", "--read-when", "使用本机 Python 环境", "--summary", "本机 Python", "--body", "使用系统自带 Python 3。"]).output().unwrap().status.success());
    let b = f.cli().args([
        "bind", "zh-demo", "--type", "infra", "--config", cfg.to_str().unwrap(),
        "--doc-lang", "中文", "--cap", "cap-local-py", "--apply", "taste-quiet-ui",
        "--constraint", "纯离线运行", "--summary", "中文绑定测试",
        "--notes", "## 项目说明\n这是真实内容。",
    ]).output().unwrap();
    assert_eq!(b.status.code(), Some(0), "{b:?}");
    let btxt = fs::read_to_string(vault.join("40-projects/zh-demo/README.md")).unwrap();
    assert!(btxt.contains("## 本机环境能力"), "{btxt}");
    assert!(btxt.contains("## 适用的个人偏好与经验"), "{btxt}");
    assert!(btxt.contains("## 项目约束"), "{btxt}");
    assert!(!btxt.contains("## Notes"), "{btxt}");
    assert!(!btxt.contains("## 备注"), "{btxt}");

    // Cross-review P2 regressions:
    // (a) Project-scoped taste under 40-projects/other-app/ MUST NOT auto-load in unbound dir.
    fs::write(
        vault.join("40-projects/other-app/taste-local.md"),
        "---\nid: taste-other-only\nkind: taste\nsummary: 仅限其他项目\nread_when: [ui]\nfacets: [ui]\n---\n仅限其他项目规则。\n",
    )
    .unwrap();
    let ctx_iso: Value = serde_json::from_slice(
        &f.cli().args(["context", "--config", cfg.to_str().unwrap(), "--cwd", unbound.to_str().unwrap(), "--facets", "ui", "--format=json"]).output().unwrap().stdout,
    )
    .unwrap();
    assert!(!ctx_iso["loaded_ids"].to_string().contains("taste-other-only"), "{ctx_iso}");

    // (b) `--doc-lang "Simplified Chinese"` renders Chinese binding headings.
    let b2 = f.cli().args([
        "bind", "zh-en-name", "--type", "infra", "--config", cfg.to_str().unwrap(),
        "--doc-lang", "Simplified Chinese", "--constraint", "纯本地", "--summary", "英文中文名",
    ]).output().unwrap();
    assert_eq!(b2.status.code(), Some(0), "{b2:?}");
    let b2txt = fs::read_to_string(vault.join("40-projects/zh-en-name/README.md")).unwrap();
    assert!(b2txt.contains("## 项目约束"), "{b2txt}");
}

#[test]
fn opt_pass_9_minimal_frontmatter_and_split_docs() {
    let f = TempFixture::new();
    let vault = f.0.join("vault");
    let cfg = f.0.join("cfg.toml");
    let repo_a = f.0.join("app-a");
    let repo_b = f.0.join("app-b");
    fs::create_dir_all(&repo_a).unwrap();
    fs::create_dir_all(&repo_b).unwrap();
    assert!(f.cli().args(["init", "--target", vault.to_str().unwrap(), "--lang", "中文"]).output().unwrap().status.success());
    fs::write(&cfg, format!("host = \"h9\"\ndefault_vault = {:?}\n", vault.to_str().unwrap())).unwrap();

    // 1. Minimal capture & new frontmatter omits path-encoded keys; legacy explicit frontmatter still works.
    let cap = f.cli().args([
        "capture", "--config", cfg.to_str().unwrap(),
        "--category=pitfall", "--authority=user-confirmed", "--scope=global",
        "--slug", "wal-lock", "--facets", "sqlite",
        "--summary", "SQLite WAL lock requires busy_timeout",
        "--body", "Symptom: database is locked. Fix: set PRAGMA busy_timeout=5000.",
    ]).output().unwrap();
    assert_eq!(cap.status.code(), Some(0), "{cap:?}");
    let cap_out = String::from_utf8_lossy(&cap.stdout);
    let obs_id = cap_out.lines().find_map(|l| l.strip_prefix("engram-ref: ")).unwrap().trim().to_string();
    let obs_path = cap_out.lines().find_map(|l| l.strip_prefix("path: ")).unwrap().trim().to_string();
    let obs_txt = fs::read_to_string(vault.join(&obs_path)).unwrap();
    assert!(!obs_txt.contains("kind: atom") && !obs_txt.contains("category: pitfall") && !obs_txt.contains("scope: global") && !obs_txt.contains(&format!("id: {obs_id}")), "{obs_txt}");

    // Nested 2-level topic paths work cleanly; 3 segments or traversal fail with exit 2.
    assert_eq!(f.cli().args(["new", "craft", "a/b/c", "--config", cfg.to_str().unwrap(), "--read-when", "test", "--summary", "Too deep"]).output().unwrap().status.code(), Some(2));
    assert_eq!(f.cli().args(["new", "craft", "../escape", "--config", cfg.to_str().unwrap(), "--read-when", "test", "--summary", "Escape"]).output().unwrap().status.code(), Some(2));
    assert_eq!(f.cli().args(["new", "note", "flat", "--config", cfg.to_str().unwrap(), "--read-when", "test", "--summary", "Missing proj"]).output().unwrap().status.code(), Some(2));
    assert_eq!(f.cli().args(["new", "note", "app-a/README", "--config", cfg.to_str().unwrap(), "--read-when", "test", "--summary", "Bad topic"]).output().unwrap().status.code(), Some(1));

    let nc = f.cli().args([
        "new", "craft", "sqlite/wal-backup", "--config", cfg.to_str().unwrap(),
        "--facets", "sqlite", "--read-when", "操作 SQLite 备份与锁超时", "--incorporates", &obs_id,
        "--summary", "SQLite 在线备份与锁超时",
        "--body", "统一使用 backup API 和 busy_timeout=5000。",
    ]).output().unwrap();
    assert_eq!(nc.status.code(), Some(0), "{nc:?}");
    let craft_txt = fs::read_to_string(vault.join("30-craft/sqlite/wal-backup.md")).unwrap();
    assert!(!craft_txt.contains("id: ") && !craft_txt.contains("kind: ") && !craft_txt.contains("updated:") && craft_txt.contains("read_when:"), "{craft_txt}");

    // 2. Bind app-a and app-b, create scoped project sub-note app-a/auth.md (minimal frontmatter).
    assert!(f.cli().args(["bind", "app-a", "--cwd", repo_a.to_str().unwrap(), "--doc-lang", "中文", "--config", cfg.to_str().unwrap(), "--summary", "项目 A"]).output().unwrap().status.success());
    assert!(f.cli().args(["bind", "app-b", "--cwd", repo_b.to_str().unwrap(), "--doc-lang", "中文", "--config", cfg.to_str().unwrap(), "--summary", "项目 B"]).output().unwrap().status.success());
    let nn = f.cli().args([
        "new", "note", "app-a/auth", "--config", cfg.to_str().unwrap(),
        "--facets", "auth", "--read-when", "修改或验证项目 A 登录态", "--summary", "项目 A 登录态策略", "--body", "仅在项目 A 使用本地会话令牌。",
    ]).output().unwrap();
    assert_eq!(nn.status.code(), Some(0), "{nn:?}");
    assert!(vault.join("40-projects/app-a/auth.md").is_file());

    // Merge using inferred ID preserves lean frontmatter (no re-injected updated:/id:/kind:).
    let mg = f.cli().args([
        "merge", "note-app-a-auth", "--config", cfg.to_str().unwrap(),
        "--append", "## 补充\n注销时清空本地缓存。",
    ]).output().unwrap();
    assert_eq!(mg.status.code(), Some(0), "{mg:?}");
    let merged_txt = fs::read_to_string(vault.join("40-projects/app-a/auth.md")).unwrap();
    assert!(!merged_txt.contains("id:") && !merged_txt.contains("kind:") && !merged_txt.contains("updated:"), "{merged_txt}");

    // Scoped L1 routing: app-a surfaces note-app-a-auth under tier=project; app-b never leaks it; --require loads it into L0.
    let ca_auth: Value = serde_json::from_slice(
        &f.cli().args(["context", "--config", cfg.to_str().unwrap(), "--cwd", repo_a.to_str().unwrap(), "--facets", "auth", "--format=json"]).output().unwrap().stdout,
    ).unwrap();
    assert!(ca_auth["previews"].as_array().unwrap().iter().any(|p| p["id"] == "note-app-a-auth" && p["tier"] == "project"), "{ca_auth}");
    let ca_req: Value = serde_json::from_slice(
        &f.cli().args(["context", "--config", cfg.to_str().unwrap(), "--cwd", repo_a.to_str().unwrap(), "--require", "note-app-a-auth", "--format=json"]).output().unwrap().stdout,
    ).unwrap();
    assert!(ca_req["loaded_ids"].to_string().contains("note-app-a-auth"), "{ca_req}");
    let cb_auth: Value = serde_json::from_slice(
        &f.cli().args(["context", "--config", cfg.to_str().unwrap(), "--cwd", repo_b.to_str().unwrap(), "--facets", "auth", "--format=json"]).output().unwrap().stdout,
    ).unwrap();
    assert!(!cb_auth["loaded_ids"].to_string().contains("note-app-a-auth") && !cb_auth["previews"].to_string().contains("note-app-a-auth"), "{cb_auth}");

    // 3. Nested domain craft doc surfaces in L1 `matched` tier with read_when and passes check --strict.
    let c_sq: Value = serde_json::from_slice(
        &f.cli().args(["context", "--config", cfg.to_str().unwrap(), "--cwd", repo_b.to_str().unwrap(), "--facets", "sqlite", "--format=json"]).output().unwrap().stdout,
    ).unwrap();
    assert!(c_sq["previews"].as_array().unwrap().iter().any(|p| p["id"] == "craft-sqlite-wal-backup" && p["tier"] == "matched"), "{c_sq}");
    assert_eq!(f.cli().args(["check", "--strict", "--config", cfg.to_str().unwrap()]).output().unwrap().status.code(), Some(0));

    // 4. Soft-budget warning emits concrete split guidance.
    let long_body = (0..165).map(|i| format!("line {i}")).collect::<Vec<_>>().join("\n");
    fs::write(vault.join("30-craft/big.md"), format!("---\nsummary: 过长文档\nfacets: [ops]\nread_when: [ops]\n---\n{long_body}\n")).unwrap();
    let long_chk = f.cli().args(["check", "--strict", "--config", cfg.to_str().unwrap()]).output().unwrap();
    assert_eq!(long_chk.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&long_chk.stdout).contains("consider splitting into focused single-topic notes"), "{long_chk:?}");
    fs::remove_file(vault.join("30-craft/big.md")).unwrap();

    // 5. Cross-review regressions:
    // (a) Non-ASCII filename under atoms/drafts/briefs MUST NOT panic Vault::load.
    fs::write(
        vault.join("00-inbox/atoms/中文观察卡片.md"),
        "---\nid: obs-20261226-zh0001\ncategory: feedback\nauthority: user-confirmed\ncreated: 2026-12-26\nsummary: 中文文件名测试\n---\n中文文件名不应触发 UTF-8 切片崩溃。\n",
    ).unwrap();
    assert_eq!(f.cli().args(["check", "--strict", "--config", cfg.to_str().unwrap()]).output().unwrap().status.code(), Some(0));

    // (b) Flattened path ID collision rejected before write (`craft/sqlite/wal-backup.md` vs `craft/sqlite-wal-backup.md`).
    let collide = f.cli().args([
        "new", "craft", "sqlite-wal-backup", "--config", cfg.to_str().unwrap(),
        "--facets", "sqlite", "--read-when", "冲突测试", "--summary", "冲突测试", "--body", "不应允许写入。",
    ]).output().unwrap();
    assert_eq!(collide.status.code(), Some(1), "{collide:?}");
    assert!(String::from_utf8_lossy(&collide.stderr).contains("already exists"), "{collide:?}");

    // (c) Project note no longer requires --facets (uses --read-when instead) and stays out of L0 unless --require'd.
    assert_eq!(f.cli().args(["new", "note", "app-a/nofacet", "--config", cfg.to_str().unwrap(), "--read-when", "仅当核对无面标签时", "--summary", "无面标签", "--body", "合法子笔记。"]).output().unwrap().status.code(), Some(0));
    let ca_bare: Value = serde_json::from_slice(
        &f.cli().args(["context", "--config", cfg.to_str().unwrap(), "--cwd", repo_a.to_str().unwrap(), "--format=json"]).output().unwrap().stdout,
    ).unwrap();
    assert!(!ca_bare["loaded_ids"].to_string().contains("note-app-a-auth"), "{ca_bare}");
    assert!(ca_bare["previews"].to_string().contains("note-app-a-nofacet"), "{ca_bare}");

    // (d) `bind --update --summary` updates matching default summary line right below # <slug> while preserving custom prose.
    assert!(f.cli().args(["bind", "app-a", "--update", "--summary", "项目 A（已升级本地服务）", "--config", cfg.to_str().unwrap()]).output().unwrap().status.success());
    let app_a_md = fs::read_to_string(vault.join("40-projects/app-a/README.md")).unwrap();
    assert!(app_a_md.contains("# app-a\n\n项目 A（已升级本地服务）\n"), "{app_a_md}");
}

#[test]
fn opt_pass_10_decoupling_inbox_previews_archived_and_no_false_conflicts() {
    let f = TempFixture::new();
    let vault = f.0.join("vault");
    let cfg = f.0.join("engram-config.toml");
    let repo_a = f.0.join("repo-a");
    let repo_b = f.0.join("repo-b");
    fs::create_dir_all(&repo_a).unwrap();
    fs::create_dir_all(&repo_b).unwrap();

    assert!(f.cli().args(["init", "--target", vault.to_str().unwrap(), "--obsidian", "--lang", "中文"]).output().unwrap().status.success());
    fs::write(&cfg, format!("host = \"mac-v10\"\ndefault_vault = {:?}\n", vault.to_str().unwrap())).unwrap();

    // 1. Product decoupling: generated AGENTS.md and SKILL.md contain ZERO references to `managit`.
    let agents_md = fs::read_to_string(vault.join("AGENTS.md")).unwrap();
    assert!(!agents_md.to_ascii_lowercase().contains("managit"), "AGENTS.md leaked managit");
    let skill_path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("skills/engram/SKILL.md");
    let skill_md = fs::read_to_string(&skill_path).unwrap();
    assert!(!skill_md.to_ascii_lowercase().contains("managit"), "SKILL.md leaked managit");

    // Create thin CORE.md and two projects with split topic notes.
    assert!(f.cli().args(["new", "core", "core", "--config", cfg.to_str().unwrap(), "--summary", "个人核心索引", "--body", "保持极简。"]).output().unwrap().status.success());
    assert!(f.cli().args(["bind", "app-a", "--cwd", repo_a.to_str().unwrap(), "--doc-lang", "中文", "--summary", "项目 A", "--config", cfg.to_str().unwrap()]).output().unwrap().status.success());
    assert!(f.cli().args(["bind", "app-b", "--cwd", repo_b.to_str().unwrap(), "--doc-lang", "中文", "--summary", "项目 B", "--config", cfg.to_str().unwrap()]).output().unwrap().status.success());
    assert!(f.cli().args(["new", "note", "app-a/verify-env", "--config", cfg.to_str().unwrap(), "--facets", "verify,cua", "--read-when", "执行项目 A 本机验证", "--summary", "项目 A 本机验证边界", "--body", "仅用独立模拟数据目录验证。"]).output().unwrap().status.success());
    assert!(f.cli().args(["new", "note", "app-b/other-note", "--config", cfg.to_str().unwrap(), "--facets", "verify", "--read-when", "执行项目 B 验证", "--summary", "项目 B 专属笔记", "--body", "不得串入项目 A 预览。"]).output().unwrap().status.success());

    // 2. Round 3 false-positive summaries (de1i8d vs sw978p) yield 0 conflicts + accurate inbox_pending.
    let cap_a = f.cli().args([
        "capture", "--config", cfg.to_str().unwrap(),
        "--category=feedback", "--authority=user-confirmed", "--scope=global", "--facets=ui,code",
        "--summary", "没记时间的骑行允许手补哪天骑的且绝不编钟点，筛选分享重扫留底与历史版本全联动",
        "--body", "保留真实时间精度，绝不伪造 00:00。",
    ]).output().unwrap();
    assert!(cap_a.status.success(), "{cap_a:?}");
    let cap_b = f.cli().args([
        "capture", "--config", cfg.to_str().unwrap(),
        "--category=feedback", "--authority=user-confirmed", "--scope=global", "--facets=ui,code",
        "--summary", "册子留底需网页一键触发、换回前先对比增删与改名随记、点头确认后支持一键反悔，且绝不动原轨迹文件",
        "--body", "高风险恢复前先对比确认并支持撤销。",
    ]).output().unwrap();
    assert!(cap_b.status.success(), "{cap_b:?}");
    let cap_a_out = String::from_utf8_lossy(&cap_a.stdout);
    let rel_a = cap_a_out.lines().find_map(|l| l.strip_prefix("path: ")).unwrap().trim().to_string();

    // 3. `context` exposes accurate inbox_pending, zero conflicts, and unloaded project sub-notes with facets (no cross-project leak).
    let ctx_out = f.cli().args([
        "context", "--config", cfg.to_str().unwrap(),
        "--cwd", repo_a.to_str().unwrap(), "--facets=ui", "--format=json",
    ]).output().unwrap();
    assert_eq!(ctx_out.status.code(), Some(0));
    let cv: Value = serde_json::from_slice(&ctx_out.stdout).unwrap();
    assert_eq!(cv["conflicts"].as_array().unwrap().len(), 0, "{cv}");
    assert_eq!(cv["inbox_pending"], 2, "{cv}");
    let previews = cv["previews"].as_array().unwrap();
    let p_a = previews.iter().find(|p| p["id"] == "note-app-a-verify-env").expect("missing unloaded project note preview");
    assert_eq!(p_a["facets"], serde_json::json!(["verify", "cua"]), "{p_a}");
    assert!(!previews.iter().any(|p| p["id"] == "note-app-b-other-note"), "leaked other project note: {previews:?}");

    let ctx_md = String::from_utf8_lossy(
        &f.cli().args([
            "context", "--config", cfg.to_str().unwrap(),
            "--cwd", repo_a.to_str().unwrap(), "--facets=ui", "--format=md",
        ]).output().unwrap().stdout,
    ).to_string();
    assert!(ctx_md.contains("inbox_pending=2"), "{ctx_md}");
    assert!(ctx_md.contains("facets=verify,cua"), "{ctx_md}");

    // 4. `inbox` for global/feedback NEVER targets or recommends CORE.md / core-profile.
    let ib_out = f.cli().args(["inbox", "--config", cfg.to_str().unwrap(), "--format=json"]).output().unwrap();
    let iv: Value = serde_json::from_slice(&ib_out.stdout).unwrap();
    let fb_group = iv["groups"].as_array().unwrap().iter().find(|g| g["scope"] == "global" && g["category"] == "feedback").unwrap();
    assert!(!fb_group["existing_targets"].as_array().unwrap().iter().any(|t| t["kind"] == "core"), "{fb_group}");
    let next = fb_group["suggested_next"].as_str().unwrap();
    assert!(!next.contains("core-profile") && !next.contains("Merge into existing"), "{next}");
    assert!(!next.contains("new core core"), "{next}");

    // 5. Setting `status: archived` on a minimal-frontmatter atom excludes it from context and inbox_pending while passing check --strict.
    let atom_a_path = vault.join(&rel_a);
    let atom_a_txt = fs::read_to_string(&atom_a_path).unwrap();
    let archived_txt = atom_a_txt.replacen("---\n", "---\nstatus: archived\n", 1);
    fs::write(&atom_a_path, archived_txt).unwrap();

    let ctx_after: Value = serde_json::from_slice(
        &f.cli().args([
            "context", "--config", cfg.to_str().unwrap(),
            "--cwd", repo_a.to_str().unwrap(), "--facets=ui", "--format=json",
        ]).output().unwrap().stdout,
    ).unwrap();
    assert_eq!(ctx_after["inbox_pending"], 1, "{ctx_after}");
    let ib_after: Value = serde_json::from_slice(
        &f.cli().args(["inbox", "--config", cfg.to_str().unwrap(), "--format=json"]).output().unwrap().stdout,
    ).unwrap();
    assert_eq!(ib_after["inbox_pending_atoms"], 1, "{ib_after}");
    assert_eq!(ib_after["suppressed_distilled_atoms"], 1, "{ib_after}");
    assert_eq!(f.cli().args(["check", "--strict", "--config", cfg.to_str().unwrap()]).output().unwrap().status.code(), Some(0));

    // 6. Codex review regressions:
    // (a) Global `env` atom with no matching 20-env card keeps `20-env/` recommendation.
    assert!(f.cli().args([
        "capture", "--config", cfg.to_str().unwrap(),
        "--category=env", "--authority=user-confirmed", "--scope=global", "--facets=docker",
        "--summary", "本机编译需使用独立容器工具链",
        "--body", "避免污染宿主环境。",
    ]).output().unwrap().status.success());
    let ib_env: Value = serde_json::from_slice(
        &f.cli().args(["inbox", "--config", cfg.to_str().unwrap(), "--format=json"]).output().unwrap().stdout,
    ).unwrap();
    let env_group = ib_env["groups"].as_array().unwrap().iter().find(|g| g["scope"] == "global" && g["category"] == "env").unwrap();
    assert!(env_group["suggested_next"].as_str().unwrap().contains("20-env/"), "{env_group}");

    // (b) Pinned project ID (`proj-legacy` at `40-projects/legacy-dir/README.md`) recommends directory slug `legacy-dir/<topic>`, not `legacy/<topic>`.
    let pinned_dir = vault.join("40-projects/legacy-dir");
    fs::create_dir_all(&pinned_dir).unwrap();
    fs::write(
        pinned_dir.join("README.md"),
        "---\nid: proj-legacy\nsummary: 历史项目\ndoc_language: 中文\n---\n# legacy-dir\n\n历史项目\n",
    ).unwrap();
    assert!(f.cli().args([
        "capture", "--config", cfg.to_str().unwrap(),
        "--category=decision", "--authority=user-confirmed", "--scope=repo:proj-legacy", "--facets=ops",
        "--summary", "本机验收必须走独立测试库",
        "--body", "防止污染本地真数据。",
    ]).output().unwrap().status.success());
    let ib_pin: Value = serde_json::from_slice(
        &f.cli().args(["inbox", "--config", cfg.to_str().unwrap(), "--format=json"]).output().unwrap().stdout,
    ).unwrap();
    let pin_group = ib_pin["groups"].as_array().unwrap().iter().find(|g| g["scope"] == "repo:proj-legacy").unwrap();
    assert!(pin_group["suggested_next"].as_str().unwrap().contains("engram new note legacy-dir/<topic>"), "{pin_group}");

    // (c) SKILL.md preserves role-based captures boundary.
    assert!(skill_md.contains("roles.captures"), "SKILL.md lost role-based captures protection");
}

#[test]
fn opt_pass_11_language_audience_split_and_trailing_punct() {
    let f = TempFixture::new();
    let vault_zh = f.0.join("vault-zh");
    let cfg_zh = f.0.join("cfg-zh.toml");
    let vault_en = f.0.join("vault-en");
    let cfg_en = f.0.join("cfg-en.toml");
    let repo_a = f.0.join("repo-a");
    let repo_b = f.0.join("repo-b");
    fs::create_dir_all(&repo_a).unwrap();
    fs::create_dir_all(&repo_b).unwrap();

    // 1. Trailing punctuation on Global vault language (`简体中文.` and `中文。`) is stripped cleanly.
    assert!(f.cli().args(["init", "--target", vault_zh.to_str().unwrap(), "--obsidian", "--lang", "简体中文."]).output().unwrap().status.success());
    fs::write(&cfg_zh, format!("host = \"h11-zh\"\ndefault_vault = {:?}\n", vault_zh.to_str().unwrap())).unwrap();
    let doc_zh = String::from_utf8_lossy(&f.cli().args(["doctor", "--config", cfg_zh.to_str().unwrap()]).output().unwrap().stdout).to_string();
    assert!(doc_zh.contains("global doc language: 简体中文\n"), "{doc_zh}");

    let agents_zh = fs::read_to_string(vault_zh.join("AGENTS.md")).unwrap();
    assert!(!agents_zh.to_ascii_lowercase().contains("managit"), "AGENTS.md leaked managit");
    let skill_md = fs::read_to_string(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("skills/engram/SKILL.md")).unwrap();
    assert!(!skill_md.to_ascii_lowercase().contains("managit"), "SKILL.md leaked managit");

    // 2. Chinese vault + English repo doc_language => Chinese bind headings + English frontmatter doc_language.
    assert!(f.cli().args(["new", "capability", "mac-local", "--config", cfg_zh.to_str().unwrap(), "--facets", "env", "--read-when", "在本机开发或测试", "--summary", "本机环境", "--body", "本机可用 Python 3。"]).output().unwrap().status.success());
    assert!(f.cli().args(["new", "taste", "ferry-ui", "--config", cfg_zh.to_str().unwrap(), "--facets", "ui", "--read-when", "设计或评审界面", "--summary", "简洁界面", "--body", "紧凑深色。"]).output().unwrap().status.success());
    let b_zh = f.cli().args([
        "bind", "cemu", "--cwd", repo_a.to_str().unwrap(), "--config", cfg_zh.to_str().unwrap(),
        "--doc-lang", "English", "--cap", "cap-mac-local", "--apply", "taste-ferry-ui",
        "--constraint", "仅限本机测试", "--summary", "侧幕项目",
    ]).output().unwrap();
    assert_eq!(b_zh.status.code(), Some(0), "{b_zh:?}");
    let cemu_txt = fs::read_to_string(vault_zh.join("40-projects/cemu/README.md")).unwrap();
    assert!(cemu_txt.contains("doc_language: English"), "{cemu_txt}");
    assert!(cemu_txt.contains("## 本机环境能力"), "{cemu_txt}");
    assert!(cemu_txt.contains("## 适用的个人偏好与经验"), "{cemu_txt}");
    assert!(cemu_txt.contains("## 项目约束"), "{cemu_txt}");
    assert!(!cemu_txt.contains("## Local Capabilities"), "{cemu_txt}");

    let ctx_zh: Value = serde_json::from_slice(
        &f.cli().args(["context", "--config", cfg_zh.to_str().unwrap(), "--cwd", repo_a.to_str().unwrap(), "--facets=ui", "--format=json"]).output().unwrap().stdout,
    ).unwrap();
    assert_eq!(ctx_zh["global_doc_language"], "简体中文", "{ctx_zh}");
    assert_eq!(ctx_zh["project_doc_language"], "English", "{ctx_zh}");

    // 3. Unset/TBD global vault language + Chinese repo doc_language => English bind headings (no fallback to project.doc_language!).
    assert!(f.cli().args(["init", "--target", vault_en.to_str().unwrap(), "--obsidian"]).output().unwrap().status.success());
    let agents_en_punct = fs::read_to_string(vault_en.join("AGENTS.md")).unwrap();
    fs::write(&cfg_en, format!("host = \"h11-en\"\ndefault_vault = {:?}\n", vault_en.to_str().unwrap())).unwrap();
    assert!(f.cli().args(["bind", "zh-repo", "--cwd", repo_b.to_str().unwrap(), "--config", cfg_en.to_str().unwrap(), "--doc-lang", "中文", "--constraint", "仅本地", "--summary", "中文仓"]).output().unwrap().status.success());
    let en_hub = fs::read_to_string(vault_en.join("40-projects/zh-repo/README.md")).unwrap();
    assert!(en_hub.contains("doc_language: 中文"), "{en_hub}");
    assert!(en_hub.contains("## Constraints"), "{en_hub}");
    assert!(!en_hub.contains("## 项目约束"), "{en_hub}");

    // Also test fullwidth CJK period `中文。`, wrapped `` `简体中文.` ``, empty-after-strip `...`, `TBD.`, and trailing-punct env secret.
    let placeholder_line = "TBD (confirm with the user after installing engram and before writing the first global vault note, then replace TBD here with the agreed language, e.g., 中文 or English).";
    for (raw, expected) in [
        ("中文。", "global doc language: 中文\n"),
        ("`简体中文.`", "global doc language: 简体中文\n"),
        ("...", "global doc language: UNCONFIGURED"),
        ("TBD.", "global doc language: UNCONFIGURED"),
    ] {
        let replaced = agents_en_punct.replace(placeholder_line, raw);
        fs::write(vault_en.join("AGENTS.md"), replaced).unwrap();
        let out = String::from_utf8_lossy(&f.cli().args(["doctor", "--config", cfg_en.to_str().unwrap()]).output().unwrap().stdout).to_string();
        assert!(out.contains(expected), "raw={raw} out={out}");
    }
    let secret_val = "example-lang-secret.";
    fs::write(vault_en.join("AGENTS.md"), agents_en_punct.replace(placeholder_line, secret_val)).unwrap();
    let sec_out = f.cli().env("MY_TEST_API_TOKEN", secret_val).args(["doctor", "--config", cfg_en.to_str().unwrap()]).output().unwrap();
    let sec_txt = String::from_utf8_lossy(&sec_out.stdout).to_string();
    assert!(sec_txt.contains("global doc language: UNCONFIGURED") && !sec_txt.contains("example-lang-secret"), "{sec_txt}");
}

#[test]
fn opt_pass_12_pure_links_and_localized_related_headings() {
    let f = TempFixture::new();
    let v_zh = f.0.join("v-zh");
    let cfg_zh = f.0.join("cfg-zh.toml");
    let v_en = f.0.join("v-en");
    let cfg_en = f.0.join("cfg-en.toml");
    let repo = f.0.join("app");
    fs::create_dir_all(&repo).unwrap();

    // Chinese vault: bind, capture --link, new --link, merge --link emit pure links + `## 相关笔记`.
    assert!(f.cli().args(["init", "--target", v_zh.to_str().unwrap(), "--obsidian", "--lang", "简体中文"]).output().unwrap().status.success());
    fs::write(&cfg_zh, format!("host = \"h12-zh\"\ndefault_vault = {:?}\n", v_zh.to_str().unwrap())).unwrap();
    assert!(f.cli().args(["new", "capability", "mac-env", "--config", cfg_zh.to_str().unwrap(), "--facets", "env", "--read-when", "本机环境核查", "--summary", "旧摘要不应被复制", "--body", "本机说明。"]).output().unwrap().status.success());
    assert!(f.cli().args(["new", "taste", "ui-style", "--config", cfg_zh.to_str().unwrap(), "--facets", "ui", "--read-when", "界面视觉评审", "--summary", "另一条不应复制的摘要", "--body", "紧凑深色。"]).output().unwrap().status.success());

    assert!(f.cli().args(["bind", "proj-one", "--cwd", repo.to_str().unwrap(), "--config", cfg_zh.to_str().unwrap(), "--doc-lang", "English", "--cap", "cap-mac-env", "--apply", "taste-ui-style", "--summary", "示例项目"]).output().unwrap().status.success());
    let btxt = fs::read_to_string(v_zh.join("40-projects/proj-one/README.md")).unwrap();
    assert!(btxt.contains("- [cap-mac-env](../../20-env/mac-env.md)\n"), "{btxt}");
    assert!(btxt.contains("- [taste-ui-style](../../10-me/taste-ui-style.md)\n"), "{btxt}");
    assert!(!btxt.contains("旧摘要不应被复制") && !btxt.contains("另一条不应复制的摘要"), "{btxt}");

    let cap_zh = f.cli().args(["capture", "--config", cfg_zh.to_str().unwrap(), "--category=feedback", "--authority=user-confirmed", "--scope=global", "--facets=ui", "--link", "taste-ui-style", "--summary", "反馈测试", "--body", "验证中文相关笔记。"]).output().unwrap();
    let cap_path = String::from_utf8_lossy(&cap_zh.stdout).lines().find_map(|l| l.strip_prefix("path: ")).unwrap().trim().to_string();
    let cap_txt = fs::read_to_string(v_zh.join(&cap_path)).unwrap();
    assert!(cap_txt.contains("## 相关笔记\n- [taste-ui-style](../../10-me/taste-ui-style.md)\n"), "{cap_txt}");
    assert!(!cap_txt.contains("## Related") && !cap_txt.contains("另一条不应复制的摘要"), "{cap_txt}");

    assert!(f.cli().args(["new", "craft", "pure-links", "--config", cfg_zh.to_str().unwrap(), "--facets", "ui", "--read-when", "核查纯链接规则", "--link", "taste-ui-style", "--summary", "纯链接经验", "--body", "正文中不含复制摘要。"]).output().unwrap().status.success());
    let craft_txt = fs::read_to_string(v_zh.join("30-craft/pure-links.md")).unwrap();
    assert!(craft_txt.contains("## 相关笔记\n- [taste-ui-style](../10-me/taste-ui-style.md)\n"), "{craft_txt}");
    assert!(!craft_txt.contains("## Related") && !craft_txt.contains("另一条不应复制的摘要"), "{craft_txt}");

    // Merge --link preserves existing legacy `— old summary` line without duplicating link, and appends new pure link cleanly.
    fs::write(
        v_zh.join("30-craft/legacy-links.md"),
        "---\nsummary: 存量链接去重\nfacets: [ui]\n---\n正文。\n\n## 相关笔记\n- [taste-ui-style](../10-me/taste-ui-style.md) — 历史旧摘要\n",
    ).unwrap();
    assert!(f.cli().args(["merge", "craft-legacy-links", "--config", cfg_zh.to_str().unwrap(), "--link", "taste-ui-style,cap-mac-env"]).output().unwrap().status.success());
    let leg_txt = fs::read_to_string(v_zh.join("30-craft/legacy-links.md")).unwrap();
    assert_eq!(leg_txt.matches("../10-me/taste-ui-style.md").count(), 1, "{leg_txt}");
    assert!(leg_txt.contains("- [cap-mac-env](../20-env/mac-env.md)\n") && !leg_txt.contains("旧摘要不应被复制"), "{leg_txt}");

    // English/TBD vault emits `## Related` with pure links (no copied summary).
    assert!(f.cli().args(["init", "--target", v_en.to_str().unwrap(), "--obsidian"]).output().unwrap().status.success());
    fs::write(&cfg_en, format!("host = \"h12-en\"\ndefault_vault = {:?}\n", v_en.to_str().unwrap())).unwrap();
    assert!(f.cli().args(["new", "taste", "en-ui", "--config", cfg_en.to_str().unwrap(), "--facets", "ui", "--read-when", "UI design review", "--summary", "Do not copy me", "--body", "Compact dark."]).output().unwrap().status.success());
    assert!(f.cli().args(["new", "craft", "en-craft", "--config", cfg_en.to_str().unwrap(), "--facets", "ui", "--read-when", "Checking pure links", "--link", "taste-en-ui", "--summary", "Pure link en", "--body", "Body."]).output().unwrap().status.success());
    let en_txt = fs::read_to_string(v_en.join("30-craft/en-craft.md")).unwrap();
    assert!(en_txt.contains("## Related\n- [taste-en-ui](../10-me/taste-en-ui.md)\n") && !en_txt.contains("Do not copy me"), "{en_txt}");

    // Still zero `managit` coupling in product template and SKILL.md.
    let agents_zh = fs::read_to_string(v_zh.join("AGENTS.md")).unwrap();
    let skill_md = fs::read_to_string(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("skills/engram/SKILL.md")).unwrap();
    assert!(!agents_zh.to_ascii_lowercase().contains("managit"));
    assert!(!skill_md.to_ascii_lowercase().contains("managit"));

    // Codex review P1 regression: `bind` rejects token-bearing target filenames for both `--cap` and `--apply`.
    let tok = format!("ghp_{}", "b".repeat(24));
    let bad_cap = v_zh.join(format!("20-env/{tok}.md"));
    let bad_taste = v_zh.join(format!("10-me/{tok}-ui.md"));
    fs::write(&bad_cap, "---\nid: cap-bad-path\nsummary: Clean\nfacets: [env]\n---\nBody.\n").unwrap();
    fs::write(&bad_taste, "---\nid: taste-bad-path\nsummary: Clean\nfacets: [ui]\n---\nBody.\n").unwrap();
    for flag in ["--cap", "--apply"] {
        let target_id = if flag == "--cap" { "cap-bad-path" } else { "taste-bad-path" };
        let res = f.cli().args(["bind", "proj-bad-link", "--type", "infra", "--config", cfg_zh.to_str().unwrap(), flag, target_id, "--summary", "坏路径测试"]).output().unwrap();
        assert_eq!(res.status.code(), Some(1), "{flag}: {res:?}");
        assert!(!String::from_utf8_lossy(&res.stderr).contains(&tok), "{flag}: {res:?}");
    }
    fs::remove_file(bad_cap).unwrap();
    fs::remove_file(bad_taste).unwrap();
}

#[test]
fn opt_pass_14_routing_indexes_read_when_and_progressive_context() {
    let f = TempFixture::new();
    let vault = f.0.join("vault");
    let cfg = f.0.join("cfg.toml");
    let repo = f.0.join("app");
    fs::create_dir_all(&repo).unwrap();

    // 1. `init` creates root INDEX.md + 4 domain INDEX.md files (no YAML, passes check --strict, zero managit).
    assert!(f.cli().args(["init", "--target", vault.to_str().unwrap(), "--obsidian", "--lang", "简体中文"]).output().unwrap().status.success());
    for idx_rel in ["INDEX.md", "10-me/INDEX.md", "20-env/INDEX.md", "30-craft/INDEX.md", "40-projects/INDEX.md"] {
        let p = vault.join(idx_rel);
        assert!(p.is_file(), "missing {idx_rel}");
        let txt = fs::read_to_string(&p).unwrap();
        assert!(!txt.starts_with("---\n"), "{idx_rel} should not require YAML: {txt}");
        assert!(!txt.to_ascii_lowercase().contains("managit"));
    }
    fs::write(&cfg, format!("host = \"h14\"\ndefault_vault = {:?}\n", vault.to_str().unwrap())).unwrap();
    let init_chk = f.cli().args(["check", "--strict", "--config", cfg.to_str().unwrap()]).output().unwrap();
    assert_eq!(init_chk.status.code(), Some(0), "{init_chk:?}");

    // Empty domain indexes are suppressed from context receipt.
    let empty_ctx: Value = serde_json::from_slice(
        &f.cli().args(["context", "--config", cfg.to_str().unwrap(), "--format=json"]).output().unwrap().stdout,
    ).unwrap();
    assert!(empty_ctx["populated_indexes"].as_array().unwrap().is_empty(), "{empty_ctx}");

    // 2. `new` rejects missing --read-when, summary > 100 chars, reserved INDEX basename.
    assert_eq!(
        f.cli().args(["new", "capability", "local-machine", "--config", cfg.to_str().unwrap(), "--summary", "本机环境"]).output().unwrap().status.code(),
        Some(2)
    );
    let long_sum = "字".repeat(101);
    assert_eq!(
        f.cli().args(["new", "capability", "local-machine", "--config", cfg.to_str().unwrap(), "--read-when", "本机开发时", "--summary", &long_sum]).output().unwrap().status.code(),
        Some(2)
    );
    assert_eq!(
        f.cli().args(["new", "capability", "INDEX", "--config", cfg.to_str().unwrap(), "--read-when", "任何时候", "--summary", "非法名"]).output().unwrap().status.code(),
        Some(1)
    );

    // 3. Populate CORE, canonical env, taste, craft, bound project + peer note without facets.
    assert!(f.cli().args(["new", "core", "core", "--config", cfg.to_str().unwrap(), "--summary", "个人核心", "--body", "## Identity & Role\n测试开发者。\n"]).output().unwrap().status.success());
    assert!(f.cli().args(["new", "capability", "local-machine", "--config", cfg.to_str().unwrap(), "--facets", "env", "--read-when", "在本机开发、构建或测试时；不适用于远端部署", "--summary", "本机主力机", "--body", "本机具备 Python 3。"]).output().unwrap().status.success());
    assert!(f.cli().args(["new", "taste", "ui", "--config", cfg.to_str().unwrap(), "--facets", "ui", "--read-when", "设计或评审界面视觉时；不涉及纯后端脚本", "--summary", "界面视觉审美", "--body", "紧凑深靛蓝。"]).output().unwrap().status.success());
    assert!(f.cli().args(["new", "craft", "sqlite-lock", "--config", cfg.to_str().unwrap(), "--facets", "db", "--read-when", "排查 SQLite 锁报错时", "--summary", "SQLite 锁排查", "--body", "先查 WAL 和 busy_timeout。"]).output().unwrap().status.success());
    assert!(f.cli().args([
        "bind", "alpha", "--cwd", repo.to_str().unwrap(), "--config", cfg.to_str().unwrap(),
        "--doc-lang", "简体中文", "--cap", "cap-local-machine", "--apply", "taste-ui",
        "--summary", "示例项目 Alpha",
    ]).output().unwrap().status.success());
    // Project peer note creates lazy 40-projects/alpha/INDEX.md without requiring --facets.
    assert!(!vault.join("40-projects/alpha/INDEX.md").exists(), "single README project should not force INDEX.md");
    assert!(f.cli().args([
        "new", "note", "alpha/decisions", "--config", cfg.to_str().unwrap(),
        "--read-when", "核对 Alpha 的个人取舍与例外时", "--summary", "Alpha 个人取舍", "--body", "仅本项目启用深浅双色。",
    ]).output().unwrap().status.success());
    assert!(vault.join("40-projects/alpha/INDEX.md").is_file(), "peer note should trigger lazy project INDEX.md");

    // Human prose outside managed index markers survives `engram index`.
    let env_idx = vault.join("20-env/INDEX.md");
    let env_idx_orig = fs::read_to_string(&env_idx).unwrap();
    fs::write(&env_idx, format!("{env_idx_orig}\n人工备注：保留这段说明。\n")).unwrap();
    assert!(f.cli().args(["index", "--config", cfg.to_str().unwrap()]).output().unwrap().status.success());
    let env_idx_after = fs::read_to_string(&env_idx).unwrap();
    assert!(env_idx_after.contains("人工备注：保留这段说明。"), "{env_idx_after}");
    assert!(env_idx_after.contains("read_when: 在本机开发、构建或测试时；不适用于远端部署"), "{env_idx_after}");

    // `check --strict` passes with zero warnings after synced writes.
    let chk_ok = f.cli().args(["check", "--strict", "--config", cfg.to_str().unwrap()]).output().unwrap();
    assert_eq!(chk_ok.status.code(), Some(0), "{chk_ok:?}");

    // 4. Drift detection: manually adding an unlisted doc causes WARN; `engram index` fixes it.
    fs::write(vault.join("30-craft/manual.md"), "---\nsummary: 手写经验\nread_when: [手写排查]\n---\n内容。\n").unwrap();
    let chk_drift = f.cli().args(["check", "--strict", "--config", cfg.to_str().unwrap()]).output().unwrap();
    assert_eq!(chk_drift.status.code(), Some(1), "{chk_drift:?}");
    assert!(String::from_utf8_lossy(&chk_drift.stdout).contains("30-craft/INDEX.md: INDEX.md is out of sync"), "{chk_drift:?}");
    assert!(f.cli().args(["index", "--config", cfg.to_str().unwrap()]).output().unwrap().status.success());
    assert_eq!(f.cli().args(["check", "--strict", "--config", cfg.to_str().unwrap()]).output().unwrap().status.code(), Some(0));

    // Legacy missing read_when, summary > 100 chars, and oversized CORE.md warn (fail --strict, pass non-strict).
    fs::write(vault.join("30-craft/legacy.md"), "---\nsummary: 缺触发词\nfacets: [ops]\n---\n内容。\n").unwrap();
    let sum120 = "长".repeat(120);
    fs::write(vault.join("30-craft/long-sum.md"), format!("---\nsummary: {sum120}\nread_when: [ops]\n---\n内容。\n")).unwrap();
    let core_orig = fs::read_to_string(vault.join("10-me/CORE.md")).unwrap();
    let big_core = format!("{core_orig}\n{}\n", (0..65).map(|i| format!("行 {i}")).collect::<Vec<_>>().join("\n"));
    fs::write(vault.join("10-me/CORE.md"), big_core).unwrap();
    assert!(f.cli().args(["index", "--config", cfg.to_str().unwrap()]).output().unwrap().status.success());
    let chk_non_strict = f.cli().args(["check", "--config", cfg.to_str().unwrap()]).output().unwrap();
    assert_eq!(chk_non_strict.status.code(), Some(0), "{chk_non_strict:?}");
    let warn_txt = String::from_utf8_lossy(&chk_non_strict.stdout);
    assert!(warn_txt.contains("missing 'read_when' trigger"), "{warn_txt}");
    assert!(warn_txt.contains("exceeds 100 chars"), "{warn_txt}");
    assert!(warn_txt.contains("exceeds soft budget (60)"), "{warn_txt}");
    // Restore CORE and remove legacy test files.
    fs::write(vault.join("10-me/CORE.md"), core_orig).unwrap();
    fs::remove_file(vault.join("30-craft/legacy.md")).unwrap();
    fs::remove_file(vault.join("30-craft/long-sum.md")).unwrap();
    fs::remove_file(vault.join("30-craft/manual.md")).unwrap();
    assert!(f.cli().args(["index", "--config", cfg.to_str().unwrap()]).output().unwrap().status.success());

    // 5. Hybrid L0/L1 context: CORE + README + requires_cap in L0; applies (bound), note (project), unmatched craft (discoverable) in L1 with rendered read_when!
    let ctx_json: Value = serde_json::from_slice(
        &f.cli().args(["context", "--config", cfg.to_str().unwrap(), "--cwd", repo.to_str().unwrap(), "--facets", "ui", "--format=json"]).output().unwrap().stdout,
    ).unwrap();
    let loaded = ctx_json["loaded_ids"].as_array().unwrap();
    for expected_l0 in ["core", "proj-alpha", "cap-local-machine"] {
        assert!(loaded.iter().any(|v| v == expected_l0), "{expected_l0} missing from L0: {loaded:?}");
    }
    for must_be_l1 in ["taste-ui", "note-alpha-decisions", "craft-sqlite-lock"] {
        assert!(!loaded.iter().any(|v| v == must_be_l1), "{must_be_l1} leaked into L0: {loaded:?}");
    }
    let previews = ctx_json["previews"].as_array().unwrap();
    assert_eq!(previews[0]["id"], "taste-ui", "{previews:?}");
    assert_eq!(previews[0]["tier"], "bound", "{previews:?}");
    assert_eq!(previews[1]["id"], "note-alpha-decisions", "{previews:?}");
    assert_eq!(previews[1]["tier"], "project", "{previews:?}");
    assert!(previews.iter().any(|p| p["id"] == "craft-sqlite-lock" && p["tier"] == "discoverable"), "{previews:?}");
    assert!(ctx_json["populated_indexes"].to_string().contains("40-projects/alpha/INDEX.md"), "{ctx_json}");
    assert!(ctx_json["available_facets"].to_string().contains("db"), "{ctx_json}");

    let ctx_md = String::from_utf8_lossy(
        &f.cli().args(["context", "--config", cfg.to_str().unwrap(), "--cwd", repo.to_str().unwrap(), "--facets", "ui", "--format=md"]).output().unwrap().stdout,
    ).to_string();
    assert!(ctx_md.contains("## Available to Read (Not Loaded)"), "{ctx_md}");
    assert!(ctx_md.contains("read_when: 设计或评审界面视觉时；不涉及纯后端脚本"), "{ctx_md}");
    assert!(ctx_md.contains("read_when: 核对 Alpha 的个人取舍与例外时"), "{ctx_md}");
    assert!(ctx_md.contains("read_when: 排查 SQLite 锁报错时"), "{ctx_md}");
    assert!(ctx_md.contains("ALREADY LOADED in full"), "{ctx_md}");

    // 6. Atom bounds: >10 pending in-scope atoms cap L0 at 10 and route overflow into L1 atom-overflow without truncating bodies.
    for i in 0..12 {
        let auth = if i < 2 { "agent-inferred" } else { "user-confirmed" };
        assert!(f.cli().args([
            "capture", "--config", cfg.to_str().unwrap(),
            "--category=feedback", "--authority", auth, "--scope=global", "--facets=ui",
            "--slug", &format!("atom-{i:02}"),
            "--summary", &format!("原子测试 {i}"),
            "--body", &format!("完整正文 {i} 不得被截断。"),
        ]).output().unwrap().status.success());
    }
    let ctx_atoms: Value = serde_json::from_slice(
        &f.cli().args(["context", "--config", cfg.to_str().unwrap(), "--cwd", repo.to_str().unwrap(), "--facets", "ui", "--format=json"]).output().unwrap().stdout,
    ).unwrap();
    assert_eq!(ctx_atoms["atom_overflow_count"], 2, "{ctx_atoms}");
    assert_eq!(
        ctx_atoms["previews"].as_array().unwrap().iter().filter(|p| p["tier"] == "atom-overflow").count(),
        2,
        "{ctx_atoms}"
    );

    // 7. Cross-review P2 regressions:
    // (a) Prefix-stripped / nested reserved INDEX filename rejected (`cap-INDEX`, `craft-INDEX`, `taste ui/INDEX`).
    for (k, slug) in [("capability", "cap-INDEX"), ("craft", "craft-INDEX"), ("taste", "ui/INDEX")] {
        let bad = f.cli().args(["new", k, slug, "--force", "--config", cfg.to_str().unwrap(), "--read-when", "test", "--summary", "bad"]).output().unwrap();
        assert_eq!(bad.status.code(), Some(1), "{k}/{slug}: {bad:?}");
        assert!(String::from_utf8_lossy(&bad.stderr).contains("INDEX"), "{bad:?}");
    }
    // (b) Nested project note (e.g. 40-projects/alpha/debug/network.md) surfaces in L1 `project` tier.
    fs::create_dir_all(vault.join("40-projects/alpha/debug")).unwrap();
    fs::write(
        vault.join("40-projects/alpha/debug/network.md"),
        "---\nsummary: Alpha 网络排查\nread_when: [排查 Alpha 网络超时]\n---\n内容。\n",
    ).unwrap();
    assert!(f.cli().args(["index", "--config", cfg.to_str().unwrap()]).output().unwrap().status.success());
    let ctx_nested: Value = serde_json::from_slice(
        &f.cli().args(["context", "--config", cfg.to_str().unwrap(), "--cwd", repo.to_str().unwrap(), "--format=json"]).output().unwrap().stdout,
    ).unwrap();
    assert!(
        ctx_nested["previews"].as_array().unwrap().iter().any(|p| p["path"] == "40-projects/alpha/debug/network.md" && p["tier"] == "project"),
        "nested project note missing from L1 project tier: {ctx_nested}"
    );
    // (c) Protected checkout inside vault (`30-craft`) is NOT modified by `bind` index sync.
    let craft_dir = vault.join("30-craft");
    let craft_idx_before = fs::read_to_string(craft_dir.join("INDEX.md")).unwrap();
    fs::write(craft_dir.join("INDEX.md"), format!("{craft_idx_before}\n<!-- engram:index:start -->\n")).unwrap(); // broken marker would error if synced
    let b_prot = f.cli().args([
        "bind", "prot-repo", "--cwd", craft_dir.to_str().unwrap(), "--config", cfg.to_str().unwrap(),
        "--doc-lang", "简体中文", "--summary", "保护测试",
    ]).output().unwrap();
    assert_eq!(b_prot.status.code(), Some(0), "{b_prot:?}");
    assert!(String::from_utf8_lossy(&b_prot.stderr).contains("skipped updating '30-craft/INDEX.md'"), "{b_prot:?}");
    // Restore craft INDEX.md and verify (d) broken unrelated index emits warning (not failure) after `new` writes doc.
    let bad_new = f.cli().args([
        "new", "craft", "written-ok", "--config", cfg.to_str().unwrap(),
        "--read-when", "test", "--summary", "写入成功", "--body", "正文已写入。",
    ]).output().unwrap();
    assert_eq!(bad_new.status.code(), Some(0), "{bad_new:?}");
    assert!(vault.join("30-craft/written-ok.md").is_file());
    assert!(String::from_utf8_lossy(&bad_new.stderr).contains("index sync failed"), "{bad_new:?}");
    fs::write(craft_dir.join("INDEX.md"), craft_idx_before).unwrap();
    assert!(f.cli().args(["index", "--config", cfg.to_str().unwrap()]).output().unwrap().status.success());
    assert_eq!(f.cli().args(["check", "--strict", "--config", cfg.to_str().unwrap()]).output().unwrap().status.code(), Some(0));
}

#[test]
fn opt_pass_15_scaffold_localization_and_slugless_core() {
    let f = TempFixture::new();
    let vault = f.0.join("vault");
    let cfg = f.0.join("cfg.toml");
    assert!(f.cli().args(["init", "--target", vault.to_str().unwrap(), "--obsidian"]).output().unwrap().status.success());
    fs::write(&cfg, format!("host = \"h15\"\ndefault_vault = {:?}\n", vault.to_str().unwrap())).unwrap();

    // 1. Slugless `engram new core --summary ...` works; other kinds still require slug.
    let nc = f.cli().args(["new", "core", "--config", cfg.to_str().unwrap(), "--summary", "核心档案", "--body", "## Identity & Role\n测试。\n"]).output().unwrap();
    assert_eq!(nc.status.code(), Some(0), "{nc:?}");
    assert!(vault.join("10-me/CORE.md").is_file());
    assert_eq!(f.cli().args(["new", "taste", "--config", cfg.to_str().unwrap(), "--read-when", "ui", "--summary", "missing slug"]).output().unwrap().status.code(), Some(2));
    assert_eq!(f.cli().args(["new", "capability", "--config", cfg.to_str().unwrap(), "--read-when", "env", "--summary", "missing slug"]).output().unwrap().status.code(), Some(2));

    // 2. While language is TBD, `engram index` keeps untouched English scaffolds untouched.
    assert!(f.cli().args(["index", "--config", cfg.to_str().unwrap()]).output().unwrap().status.success());
    let root_tbd = fs::read_to_string(vault.join("INDEX.md")).unwrap();
    let me_tbd = fs::read_to_string(vault.join("10-me/INDEX.md")).unwrap();
    assert!(root_tbd.contains("# Vault Index"), "{root_tbd}");
    assert!(me_tbd.contains("# Profile & Taste"), "{me_tbd}");

    // 3. Customize 1 byte in 30-craft/INDEX.md suffix, confirm Chinese in AGENTS.md, then run `engram index`.
    let craft_orig = fs::read_to_string(vault.join("30-craft/INDEX.md")).unwrap();
    fs::write(vault.join("30-craft/INDEX.md"), format!("{craft_orig}\n ")).unwrap();
    let agents = fs::read_to_string(vault.join("AGENTS.md")).unwrap();
    let placeholder = "TBD (confirm with the user after installing engram and before writing the first global vault note, then replace TBD here with the agreed language, e.g., 中文 or English).";
    fs::write(vault.join("AGENTS.md"), agents.replace(placeholder, "简体中文")).unwrap();

    let idx_zh = f.cli().args(["index", "--config", cfg.to_str().unwrap()]).output().unwrap();
    assert_eq!(idx_zh.status.code(), Some(0), "{idx_zh:?}");
    let root_zh = fs::read_to_string(vault.join("INDEX.md")).unwrap();
    let me_zh = fs::read_to_string(vault.join("10-me/INDEX.md")).unwrap();
    let env_zh = fs::read_to_string(vault.join("20-env/INDEX.md")).unwrap();
    let craft_after = fs::read_to_string(vault.join("30-craft/INDEX.md")).unwrap();
    assert!(root_zh.contains("# 知识库总索引"), "{root_zh}");
    assert!(me_zh.contains("# 个人与偏好") && me_zh.contains("[CORE](CORE.md)"), "{me_zh}");
    assert!(env_zh.contains("# 本机与工具环境"), "{env_zh}");
    assert!(craft_after.contains("# Reusable Craft"), "customized suffix must preserve English scaffold: {craft_after}");

    // Idempotent second run reports up to date.
    let idx_idem = f.cli().args(["index", "--config", cfg.to_str().unwrap()]).output().unwrap();
    assert!(String::from_utf8_lossy(&idx_idem.stdout).contains("up to date"), "{idx_idem:?}");

    // 4. Switching confirmed language back to English localizes untouched Chinese scaffolds cleanly (not when TBD).
    let agents_en = fs::read_to_string(vault.join("AGENTS.md")).unwrap().replace("简体中文", "English");
    fs::write(vault.join("AGENTS.md"), agents_en).unwrap();
    assert!(f.cli().args(["index", "--config", cfg.to_str().unwrap()]).output().unwrap().status.success());
    assert!(fs::read_to_string(vault.join("INDEX.md")).unwrap().contains("# Vault Index"));
    assert!(fs::read_to_string(vault.join("10-me/INDEX.md")).unwrap().contains("# Profile & Taste"));

    // Confirm TBD preserves untouched Chinese scaffold (write Chinese scaffold first, revert AGENTS.md to TBD).
    let agents_zh2 = fs::read_to_string(vault.join("AGENTS.md")).unwrap().replace("English", "简体中文");
    fs::write(vault.join("AGENTS.md"), agents_zh2).unwrap();
    assert!(f.cli().args(["index", "--config", cfg.to_str().unwrap()]).output().unwrap().status.success());
    let agents_tbd = fs::read_to_string(vault.join("AGENTS.md")).unwrap().replace("简体中文", placeholder);
    fs::write(vault.join("AGENTS.md"), agents_tbd).unwrap();
    assert!(f.cli().args(["index", "--config", cfg.to_str().unwrap()]).output().unwrap().status.success());
    assert!(fs::read_to_string(vault.join("INDEX.md")).unwrap().contains("# 知识库总索引"), "TBD must never silently revert Chinese scaffold");
    assert_eq!(f.cli().args(["check", "--strict", "--config", cfg.to_str().unwrap()]).output().unwrap().status.code(), Some(0));
}

#[test]
fn opt_pass_16_localized_index_link_labels() {
    let f = TempFixture::new();
    let vault = f.0.join("vault");
    let cfg = f.0.join("cfg.toml");
    assert!(f.cli().args(["init", "--target", vault.to_str().unwrap(), "--obsidian"]).output().unwrap().status.success());
    fs::write(&cfg, format!("host = \"h16\"\ndefault_vault = {:?}\n", vault.to_str().unwrap())).unwrap();

    assert!(f.cli().args(["bind", "proj-x", "--type", "infra", "--config", cfg.to_str().unwrap(), "--doc-lang", "中文", "--summary", "项目 X"]).output().unwrap().status.success());
    assert!(f.cli().args(["new", "note", "proj-x/verification", "--config", cfg.to_str().unwrap(), "--read-when", "验收项目 X", "--summary", "验收说明", "--body", "仅限本项目。"]).output().unwrap().status.success());

    // 1. TBD uses [index].
    let proj_idx_tbd = fs::read_to_string(vault.join("40-projects/INDEX.md")).unwrap();
    assert!(proj_idx_tbd.contains("· [index](proj-x/INDEX.md)"), "{proj_idx_tbd}");
    assert_eq!(f.cli().args(["check", "--strict", "--config", cfg.to_str().unwrap()]).output().unwrap().status.code(), Some(0));

    // 2. Switching AGENTS.md to 简体中文 triggers drift warning until `engram index` updates label to [目录].
    let placeholder = "TBD (confirm with the user after installing engram and before writing the first global vault note, then replace TBD here with the agreed language, e.g., 中文 or English).";
    let agents = fs::read_to_string(vault.join("AGENTS.md")).unwrap();
    fs::write(vault.join("AGENTS.md"), agents.replace(placeholder, "简体中文")).unwrap();
    let drift = f.cli().args(["check", "--strict", "--config", cfg.to_str().unwrap()]).output().unwrap();
    assert_eq!(drift.status.code(), Some(1), "{drift:?}");
    assert!(String::from_utf8_lossy(&drift.stdout).contains("40-projects/INDEX.md: INDEX.md is out of sync"), "{drift:?}");

    assert!(f.cli().args(["index", "--config", cfg.to_str().unwrap()]).output().unwrap().status.success());
    let proj_idx_zh = fs::read_to_string(vault.join("40-projects/INDEX.md")).unwrap();
    assert!(proj_idx_zh.contains("· [目录](proj-x/INDEX.md)"), "{proj_idx_zh}");
    assert!(!proj_idx_zh.contains("· [index]"), "{proj_idx_zh}");
    assert_eq!(f.cli().args(["check", "--strict", "--config", cfg.to_str().unwrap()]).output().unwrap().status.code(), Some(0));
    assert!(String::from_utf8_lossy(&f.cli().args(["index", "--config", cfg.to_str().unwrap()]).output().unwrap().stdout).contains("up to date"));

    // 3. Switching back to English restores [index].
    let agents_en = fs::read_to_string(vault.join("AGENTS.md")).unwrap().replace("简体中文", "English");
    fs::write(vault.join("AGENTS.md"), agents_en).unwrap();
    assert!(f.cli().args(["index", "--config", cfg.to_str().unwrap()]).output().unwrap().status.success());
    let proj_idx_en = fs::read_to_string(vault.join("40-projects/INDEX.md")).unwrap();
    assert!(proj_idx_en.contains("· [index](proj-x/INDEX.md)"), "{proj_idx_en}");
    assert_eq!(f.cli().args(["check", "--strict", "--config", cfg.to_str().unwrap()]).output().unwrap().status.code(), Some(0));
}

#[test]
fn opt_pass_17_entries_first_index_scaffold_and_safe_upgrade() {
    let f = TempFixture::new();
    let vault = f.0.join("vault");
    let cfg = f.0.join("cfg.toml");
    assert!(f.cli().args(["init", "--target", vault.to_str().unwrap(), "--obsidian"]).output().unwrap().status.success());
    fs::write(&cfg, format!("host = \"h17\"\ndefault_vault = {:?}\n", vault.to_str().unwrap())).unwrap();

    // 1. Fresh `init` places managed block BEFORE canonical slot hints (entries-first).
    let me_init = fs::read_to_string(vault.join("10-me/INDEX.md")).unwrap();
    let start_pos = me_init.find("<!-- engram:index:start -->").unwrap();
    let end_pos = me_init.find("<!-- engram:index:end -->").unwrap();
    let hints_pos = me_init.find("Canonical slots:").unwrap();
    assert!(start_pos < end_pos && end_pos < hints_pos, "expected entries before hints:\n{me_init}");

    // Lazy subdir INDEX.md puts CLI-sync notice in footer, not above entries.
    assert!(f.cli().args(["bind", "proj-y", "--type", "infra", "--config", cfg.to_str().unwrap(), "--doc-lang", "English", "--summary", "Project Y"]).output().unwrap().status.success());
    assert!(f.cli().args(["new", "note", "proj-y/decisions", "--config", cfg.to_str().unwrap(), "--read-when", "reviewing Project Y choices", "--summary", "Decisions", "--body", "Choice."]).output().unwrap().status.success());
    let sub_idx = fs::read_to_string(vault.join("40-projects/proj-y/INDEX.md")).unwrap();
    let sub_start = sub_idx.find("<!-- engram:index:start -->").unwrap();
    let sub_end = sub_idx.find("<!-- engram:index:end -->").unwrap();
    let sub_note = sub_idx.find("Directory index (CLI maintains").unwrap();
    assert!(sub_start < sub_end && sub_end < sub_note, "expected subdir entries before sync note:\n{sub_idx}");

    // 2. While TBD, untouched legacy English 0.0.15-0.0.16 scaffolds upgrade in place (without flipping language),
    //    whereas a 1-byte customized legacy scaffold is preserved untouched.
    let legacy_en_env = "# Environment & Capabilities\n\nLocal host facts, toolchains, remote hosts, and non-secret capability notes.\n\nCanonical slots: `local-machine.md`, `toolchains.md`, `remote-hosts.md`, `<capability>.md` (create only when evidence exists).\n\n<!-- engram:index:start -->\n<!-- engram:index:end -->\n";
    let legacy_en_craft = "# Reusable Craft\n\nCross-project pitfalls, diagnostic paths, and verified engineering lessons.\n\nSplit by topic as `<topic>.md` or `<domain>/<topic>.md`, each with explicit `read_when` triggers.\n\n<!-- engram:index:start -->\n<!-- engram:index:end -->\n \n";
    fs::write(vault.join("20-env/INDEX.md"), legacy_en_env).unwrap();
    fs::write(vault.join("30-craft/INDEX.md"), legacy_en_craft).unwrap();

    let up_tbd = f.cli().args(["index", "--config", cfg.to_str().unwrap()]).output().unwrap();
    assert_eq!(up_tbd.status.code(), Some(0), "{up_tbd:?}");
    let env_after_tbd = fs::read_to_string(vault.join("20-env/INDEX.md")).unwrap();
    assert!(env_after_tbd.find("<!-- engram:index:end -->").unwrap() < env_after_tbd.find("Canonical slots:").unwrap(), "{env_after_tbd}");
    let craft_after_tbd = fs::read_to_string(vault.join("30-craft/INDEX.md")).unwrap();
    assert!(craft_after_tbd.find("Split by topic").unwrap() < craft_after_tbd.find("<!-- engram:index:start -->").unwrap(), "customized legacy file must stay untouched:\n{craft_after_tbd}");

    // Untouched legacy Chinese scaffold stays untouched while TBD!
    let legacy_zh_proj = "# 项目笔记\n\n各项目的个人视角概览、偏好取舍与本机验证边界（新开发者改动代码必需的规格放进代码仓库）。\n\n常用结构：`<slug>/README.md`；当确有独立检索价值时再拆 `decisions.md`、`verification.md` 或 `<topic>.md`。\n\n<!-- engram:index:start -->\n- [proj-y](proj-y/README.md) — Project Y · [index](proj-y/INDEX.md)\n<!-- engram:index:end -->\n";
    fs::write(vault.join("40-projects/INDEX.md"), legacy_zh_proj).unwrap();
    assert!(f.cli().args(["index", "--config", cfg.to_str().unwrap()]).output().unwrap().status.success());
    let proj_still_legacy = fs::read_to_string(vault.join("40-projects/INDEX.md")).unwrap();
    assert!(proj_still_legacy.find("常用结构：").unwrap() < proj_still_legacy.find("<!-- engram:index:start -->").unwrap(), "TBD must not touch legacy Chinese scaffold:\n{proj_still_legacy}");

    // 3. Once language is confirmed as 简体中文, untouched legacy Chinese & current English scaffolds all upgrade to entries-first Chinese.
    let placeholder = "TBD (confirm with the user after installing engram and before writing the first global vault note, then replace TBD here with the agreed language, e.g., 中文 or English).";
    let agents = fs::read_to_string(vault.join("AGENTS.md")).unwrap();
    fs::write(vault.join("AGENTS.md"), agents.replace(placeholder, "简体中文")).unwrap();
    assert!(f.cli().args(["index", "--config", cfg.to_str().unwrap()]).output().unwrap().status.success());

    let proj_zh = fs::read_to_string(vault.join("40-projects/INDEX.md")).unwrap();
    assert!(proj_zh.find("<!-- engram:index:end -->").unwrap() < proj_zh.find("常用结构：").unwrap(), "{proj_zh}");
    assert!(proj_zh.contains("· [目录](proj-y/INDEX.md)"), "{proj_zh}");
    let env_zh = fs::read_to_string(vault.join("20-env/INDEX.md")).unwrap();
    assert!(env_zh.find("<!-- engram:index:end -->").unwrap() < env_zh.find("常用槽位：").unwrap(), "{env_zh}");
    let sub_zh = fs::read_to_string(vault.join("40-projects/proj-y/INDEX.md")).unwrap();
    assert!(sub_zh.find("<!-- engram:index:end -->").unwrap() < sub_zh.find("目录索引（由 CLI").unwrap(), "{sub_zh}");
    // Customized 30-craft/INDEX.md remains untouched English.
    let craft_still = fs::read_to_string(vault.join("30-craft/INDEX.md")).unwrap();
    assert!(craft_still.contains("# Reusable Craft"), "{craft_still}");

    // Strictly idempotent on second run and clean under check --strict.
    let idem = f.cli().args(["index", "--config", cfg.to_str().unwrap()]).output().unwrap();
    assert!(String::from_utf8_lossy(&idem.stdout).contains("up to date"), "{idem:?}");
    assert_eq!(f.cli().args(["check", "--strict", "--config", cfg.to_str().unwrap()]).output().unwrap().status.code(), Some(0));

    // 4. CRLF and extra trailing blank lines outside markers stay preserved verbatim and never cause two-run migration.
    let legacy_crlf = "# Environment & Capabilities\r\n\r\nLocal host facts, toolchains, remote hosts, and non-secret capability notes.\r\n\r\nCanonical slots: `local-machine.md`, `toolchains.md`, `remote-hosts.md`, `<capability>.md` (create only when evidence exists).\r\n\r\n<!-- engram:index:start -->\r\n<!-- engram:index:end -->\r\n";
    let legacy_extra_nl = "# 可复用经验\n\n跨项目通用的踩坑记录、排障思路与已验证做法。\n\n按主题拆分为 `<topic>.md` 或 `<domain>/<topic>.md`；每篇写清 `read_when` 触发条件与排除边界。\n\n<!-- engram:index:start -->\n<!-- engram:index:end -->\n\n";
    fs::write(vault.join("20-env/INDEX.md"), legacy_crlf).unwrap();
    fs::write(vault.join("30-craft/INDEX.md"), legacy_extra_nl).unwrap();
    assert!(f.cli().args(["index", "--config", cfg.to_str().unwrap()]).output().unwrap().status.success());
    let env_r1 = fs::read_to_string(vault.join("20-env/INDEX.md")).unwrap();
    let craft_r1 = fs::read_to_string(vault.join("30-craft/INDEX.md")).unwrap();
    assert!(env_r1.contains("Canonical slots:") && env_r1.contains("\r\n"), "CRLF legacy scaffold must remain untouched:\n{env_r1:?}");
    assert_eq!(craft_r1, legacy_extra_nl, "extra trailing blank line must remain untouched");
    let idem2 = f.cli().args(["index", "--config", cfg.to_str().unwrap()]).output().unwrap();
    assert!(String::from_utf8_lossy(&idem2.stdout).contains("up to date"), "second run must not rewrite again: {idem2:?}");
    assert_eq!(fs::read_to_string(vault.join("20-env/INDEX.md")).unwrap(), env_r1);
    assert_eq!(fs::read_to_string(vault.join("30-craft/INDEX.md")).unwrap(), craft_r1);
}
