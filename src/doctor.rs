use crate::check::{check_obsidian_config, check_vault};
use crate::cli::Args;
use crate::config::{contains_sensitive_env, home_dir, CapabilityBinding, ResolvedConfig};
use crate::capture::find_secret;
use crate::Result;
use serde::Serialize;
use std::collections::BTreeMap;
use std::io::{self, Read};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

const MAX_PROBE_BUFFER: usize = 8192;

#[derive(Debug, Clone, Serialize)]
pub struct CapabilityStatus {
    pub id: String,
    pub status: String,
    pub requires_local: bool,
    pub doc_path: Option<String>,
    pub description: Option<String>,
    pub host: Option<String>,
    pub meta: BTreeMap<String, String>,
    pub probe_output: Option<String>,
}

fn sanitize_probe_text(raw: &[u8]) -> String {
    let text = String::from_utf8_lossy(raw);
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if find_secret(trimmed) || contains_sensitive_env(trimmed) {
        return "<redacted>".to_string();
    }
    if trimmed.chars().count() > 240 {
        let head: String = trimmed.chars().take(240).collect();
        format!("{head}...")
    } else {
        trimmed.to_string()
    }
}

#[cfg(unix)]
fn drain_nonblocking(reader: &mut std::os::unix::net::UnixStream, out: &mut Vec<u8>) -> io::Result<()> {
    let mut buf = [0u8; 4096];
    for _ in 0..8 {
        if out.len() >= MAX_PROBE_BUFFER {
            // Drain remaining bytes without growing memory.
            match reader.read(&mut buf) {
                Ok(0) => break,
                Ok(_) => continue,
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                Err(e) => return Err(e),
            }
        }
        match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                let take = n.min(MAX_PROBE_BUFFER - out.len());
                out.extend_from_slice(&buf[..take]);
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

#[cfg(unix)]
pub fn run_probe(script: &str, timeout_ms: u64) -> (bool, String) {
    use std::os::unix::io::OwnedFd;
    use std::os::unix::net::UnixStream;
    use std::os::unix::process::CommandExt;

    let (mut stdout_r, stdout_w) = match UnixStream::pair() {
        Ok(p) => p,
        Err(e) => return (false, format!("probe pipe error: {e}")),
    };
    let (mut stderr_r, stderr_w) = match UnixStream::pair() {
        Ok(p) => p,
        Err(e) => return (false, format!("probe pipe error: {e}")),
    };
    if stdout_r.set_nonblocking(true).is_err() || stderr_r.set_nonblocking(true).is_err() {
        return (false, "probe nonblocking setup failed".into());
    }

    let mut child = match Command::new("sh")
        .args(["-c", script])
        .stdin(Stdio::null())
        .stdout(Stdio::from(OwnedFd::from(stdout_w)))
        .stderr(Stdio::from(OwnedFd::from(stderr_w)))
        .process_group(0)
        .spawn()
    {
        Ok(c) => c,
        Err(e) => return (false, format!("failed to spawn probe: {e}")),
    };

    let deadline = Instant::now() + Duration::from_millis(timeout_ms);
    let mut out = Vec::new();
    let mut err = Vec::new();
    let mut timed_out = false;
    let status = loop {
        let _ = drain_nonblocking(&mut stdout_r, &mut out);
        let _ = drain_nonblocking(&mut stderr_r, &mut err);
        match child.try_wait() {
            Ok(Some(st)) => break Some(st),
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(15)),
            Ok(None) => {
                timed_out = true;
                let group = format!("-{}", child.id());
                let _ = Command::new("/bin/kill").args(["-KILL", "--", &group]).output();
                let _ = child.kill();
                break child.wait().ok();
            }
            Err(_) => break None,
        }
    };
    let _ = drain_nonblocking(&mut stdout_r, &mut out);
    let _ = drain_nonblocking(&mut stderr_r, &mut err);

    let s_out = sanitize_probe_text(&out);
    let s_err = sanitize_probe_text(&err);
    let combined = match (s_out.is_empty(), s_err.is_empty()) {
        (true, true) => String::new(),
        (false, true) => s_out,
        (true, false) => s_err,
        (false, false) => format!("{s_out} | {s_err}"),
    };

    if timed_out {
        return (false, format!("probe timed out after {timeout_ms}ms"));
    }
    match status {
        Some(st) if st.success() => (true, combined),
        Some(st) => {
            let code = st.code().map(|c| c.to_string()).unwrap_or_else(|| "signal".into());
            let detail = if combined.is_empty() {
                format!("exit code {code}")
            } else {
                format!("exit code {code}: {combined}")
            };
            (false, detail)
        }
        None => (false, "probe status unavailable".into()),
    }
}

#[cfg(not(unix))]
pub fn run_probe(script: &str, _timeout_ms: u64) -> (bool, String) {
    match Command::new("sh").args(["-c", script]).output() {
        Ok(o) => {
            let out = sanitize_probe_text(&o.stdout);
            let err = sanitize_probe_text(&o.stderr);
            let combined = if !out.is_empty() && !err.is_empty() {
                format!("{out} | {err}")
            } else {
                format!("{out}{err}")
            };
            (o.status.success(), combined)
        }
        Err(e) => (false, format!("failed to spawn probe: {e}")),
    }
}

pub fn resolve_capability(
    cap_id: &str,
    requires_local: bool,
    doc_exists: bool,
    doc_path: Option<String>,
    doc_summary: Option<String>,
    binding: Option<&CapabilityBinding>,
    probe: bool,
) -> CapabilityStatus {
    let Some(binding) = binding else {
        let status = if doc_exists && !requires_local {
            "PORTABLE_ONLY"
        } else {
            "UNRESOLVED_CAPABILITY"
        };
        return CapabilityStatus {
            id: cap_id.to_string(),
            status: status.to_string(),
            requires_local,
            doc_path,
            description: doc_summary,
            host: None,
            meta: BTreeMap::new(),
            probe_output: None,
        };
    };

    let (status, probe_output) = if probe {
        if let Some(ref cmd) = binding.probe {
            let (ok, out) = run_probe(cmd, 5000);
            (
                if ok { "PROBE_OK" } else { "PROBE_FAILED" }.to_string(),
                Some(out),
            )
        } else {
            ("RESOLVED_NO_PROBE".to_string(), None)
        }
    } else {
        ("RESOLVED_UNPROBED".to_string(), None)
    };

    CapabilityStatus {
        id: cap_id.to_string(),
        status,
        requires_local,
        doc_path,
        description: binding.description.clone().or(doc_summary),
        host: binding.host.clone(),
        meta: binding.redacted_meta(),
        probe_output,
    }
}

#[derive(Debug, Clone, Serialize)]
struct DoctorReport {
    host: String,
    config_path: Option<String>,
    config_exists: bool,
    vault_root: String,
    engram_toml: String,
    global_doc_language: Option<String>,
    obsidian_warnings: Vec<String>,
    skill_installed: bool,
    check_errors: usize,
    check_warnings: usize,
    unbound_local_capabilities: Vec<String>,
    undocumented_capabilities: Vec<String>,
    inbox_pending_atoms: usize,
    capabilities: Vec<CapabilityStatus>,
}

pub(crate) fn run(args: &Args, cfg: &ResolvedConfig) -> Result<u8> {
    let do_probe = args.flag("--probe");
    let strict_caps = args.flag("--strict-caps");
    let format = args.get("--format").unwrap_or("text");
    let check = match check_vault(cfg) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("engram: {e}");
            return Ok(2);
        }
    };
    let obsidian_warnings = check_obsidian_config(&cfg.vault_root).unwrap_or_default();
    let skill_installed = home_dir()
        .map(|h| h.join(".agents/skills/engram/SKILL.md").is_file())
        .unwrap_or(false);

    let vault_opt = crate::vault::Vault::load(&cfg.vault_root, &cfg.vault_config).ok();
    let global_doc_language = vault_opt
        .as_ref()
        .and_then(|v| crate::init::extract_global_vault_language(&v.root_files));
    let mut capabilities: Vec<CapabilityStatus> = cfg
        .capabilities
        .iter()
        .map(|(id, binding)| {
            let cap_doc = vault_opt.as_ref().and_then(|v| {
                v.find_unique(id).filter(|d| {
                    d.active()
                        && d.kind() == "capability"
                        && !d.meta.id.as_deref().is_some_and(|cid| v.is_suppressed(cid))
                })
            });
            resolve_capability(
                id,
                cap_doc.is_some_and(|d| d.meta.requires_local),
                cap_doc.is_some(),
                cap_doc.map(|d| d.rel_path.clone()),
                cap_doc.and_then(|d| d.meta.summary.clone()),
                Some(binding),
                do_probe,
            )
        })
        .collect();

    let mut seen_portable = std::collections::BTreeSet::new();
    let mut unbound_local_capabilities = Vec::new();
    if let Some(ref vault) = vault_opt {
        for doc in &vault.docs {
            if !doc.active() || doc.kind() != "project" {
                continue;
            }
            let pid = doc.meta.id.as_deref().unwrap_or(&doc.rel_path);
            if doc.meta.id.as_deref().is_some_and(|id| vault.is_suppressed(id)) {
                continue;
            }
            for cap_id in &doc.meta.requires_cap {
                if cfg.capabilities.contains_key(cap_id) {
                    continue;
                }
                let cap_doc = vault.find_unique(cap_id).filter(|d| {
                    d.active()
                        && d.kind() == "capability"
                        && !d.meta.id.as_deref().is_some_and(|id| vault.is_suppressed(id))
                });
                let needs_local = cap_doc.is_none_or(|d| d.meta.requires_local);
                if needs_local {
                    unbound_local_capabilities.push(format!("{pid}:{cap_id}"));
                } else if seen_portable.insert(cap_id.clone()) {
                    let cd = cap_doc.unwrap();
                    capabilities.push(resolve_capability(
                        cap_id,
                        false,
                        true,
                        Some(cd.rel_path.clone()),
                        cd.meta.summary.clone(),
                        None,
                        false,
                    ));
                }
            }
        }
    }

    let undocumented_capabilities = vault_opt
        .as_ref()
        .map(|v| crate::inbox::collect_undocumented_capabilities(cfg, v))
        .unwrap_or_default();
    let inbox_pending_atoms = vault_opt
        .as_ref()
        .map(crate::inbox::count_pending_atoms)
        .unwrap_or(0);

    let report = DoctorReport {
        host: cfg.host.clone(),
        config_path: cfg.config_path.as_ref().map(|p| p.display().to_string()),
        config_exists: cfg.config_exists,
        vault_root: cfg.vault_root.display().to_string(),
        engram_toml: "ok".to_string(),
        global_doc_language,
        obsidian_warnings,
        skill_installed,
        check_errors: check.errors.len(),
        check_warnings: check.warnings.len(),
        unbound_local_capabilities,
        undocumented_capabilities,
        inbox_pending_atoms,
        capabilities,
    };

    if format == "json" {
        let json = serde_json::to_string_pretty(&report)
            .map_err(|e| format!("failed to serialize doctor JSON: {e}"))?;
        println!("{json}");
    } else {
        println!("host: {}", report.host);
        println!(
            "config: {} ({})",
            report.config_path.as_deref().unwrap_or("none"),
            if report.config_exists { "found" } else { "missing" }
        );
        println!("vault: {}", report.vault_root);
        println!("engram.toml: {}", report.engram_toml);
        println!(
            "global doc language: {}",
            report
                .global_doc_language
                .as_deref()
                .unwrap_or("UNCONFIGURED (confirm with user in AGENTS.md)")
        );
        println!(
            "skill (~/.agents/skills/engram/SKILL.md): {}",
            if report.skill_installed { "installed" } else { "not installed" }
        );
        println!(
            "vault check: {} error(s), {} warning(s)",
            report.check_errors, report.check_warnings
        );
        for w in &report.obsidian_warnings {
            println!("obsidian WARN: {w}");
        }
        if !report.unbound_local_capabilities.is_empty() {
            println!(
                "unbound local capabilities WARN: {}",
                report.unbound_local_capabilities.join(", ")
            );
        }
        if !report.undocumented_capabilities.is_empty() {
            println!(
                "undocumented capabilities WARN (no 20-env card): {}",
                report.undocumented_capabilities.join(", ")
            );
        }
        println!("inbox pending atoms: {}", report.inbox_pending_atoms);
        if !report.capabilities.is_empty() {
            println!("capabilities:");
            for cap in &report.capabilities {
                println!("  - {}: {}", cap.id, cap.status);
                if let Some(ref out) = cap.probe_output {
                    if !out.is_empty() {
                        println!("    probe: {out}");
                    }
                }
            }
        }
    }

    if report.check_errors > 0 {
        Ok(1)
    } else if strict_caps
        && (!report.unbound_local_capabilities.is_empty()
            || report
                .capabilities
                .iter()
                .any(|c| c.status == "PROBE_FAILED"))
    {
        Ok(4)
    } else {
        Ok(0)
    }
}
