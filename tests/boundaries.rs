use std::{fs, path::PathBuf, process::{Command, Output}, sync::atomic::{AtomicUsize, Ordering}, time::{SystemTime, UNIX_EPOCH}};

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!(
            "engram-boundaries-{}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed),
            SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        Self(root)
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_engram"))
            .current_dir(&self.0)
            .env("HOME", &self.0)
            .env_remove("ENGRAM_CONFIG")
            .env_remove("ENGRAM_VAULT")
            .env_remove("CODESKTOP")
            .args(args).output().unwrap()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            fs::remove_dir_all(&self.0).unwrap();
        } else {
            eprintln!("Fixture retained at {}", self.0.display());
        }
    }
}

#[test]
fn help_version_and_invalid_arguments() {
    let f = Fixture::new();
    for name in ["", "init", "check", "doctor", "bind", "capture", "context"] {
        for flag in ["--help", "-h", "--version", "-V"] {
            let args = if name.is_empty() { vec![flag] } else { vec![name, flag] };
            let result = f.run(&args);
            assert!(result.status.success(), "{args:?}");
            let text = String::from_utf8(result.stdout).unwrap();
            assert!(text.contains(if flag.ends_with('h') || flag == "--help" { "engram" } else { env!("CARGO_PKG_VERSION") }));
        }
    }
    for args in [&["unknown"][..], &["context", "--budget", "-1"], &["check", "--format", "md"], &["capture", "--summary"], &["init", "--target", "v", "--unknown"]] {
        assert_eq!(f.run(args).status.code(), Some(2), "{args:?}");
    }
    assert!(!f.0.join("v").exists());
}

#[test]
fn config_resolution_and_invalid_vaults() {
    let f = Fixture::new();
    assert_eq!(f.run(&["check"]).status.code(), Some(2));
    assert!(f.run(&["init", "--target", "v"]).status.success());
    let config = f.0.join(".config/engram");
    fs::create_dir_all(&config).unwrap();
    fs::write(config.join("config.toml"), "default_vault = 'main'\n[vaults]\nmain = '$HOME/v'\nother = '~/v'\n").unwrap();
    for args in [&["check"][..], &["--vault", "other", "check"], &["check", "--vault", "main"]] {
        assert!(f.run(args).status.success(), "{args:?}");
    }
    for args in [&["check", "--vault", "." ][..], &["check", "--vault", "v/engram.toml"], &["check", "--vault", "v", "--config", "missing"]] {
        assert_eq!(f.run(args).status.code(), Some(2), "{args:?}");
    }
    fs::write(f.0.join("v/engram.toml"), "version=2").unwrap();
    assert_eq!(f.run(&["check"]).status.code(), Some(2));
}

#[cfg(unix)]
#[test]
fn write_boundaries_and_private_capability_values() {
    let f = Fixture::new();
    assert!(f.run(&["init", "--target", "v"]).status.success());
    let v = f.0.join("v");
    let outside = f.0.join("outside");
    fs::create_dir(&outside).unwrap();
    std::os::unix::fs::symlink(&outside, v.join("40-projects/escape")).unwrap();
    assert_eq!(f.run(&["bind", "escape", "--vault", "v", "--cwd", "outside", "--force"]).status.code(), Some(1));
    assert_eq!(f.run(&["bind", "nested", "--vault", "v", "--cwd", "."]).status.code(), Some(1));
    assert!(!v.join("40-projects/nested").exists());
    assert_eq!(fs::read_dir(&outside).unwrap().count(), 0);
    fs::write(f.0.join("config"), "[capabilities.demo]\napp='editor'\napi_key='private-value'\nprobe='echo ready'\n").unwrap();
    let output = f.run(&["doctor", "--vault", "v", "--config", "config", "--format", "json"]);
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains("editor"));
    assert!(!text.contains("private-value"));
}
