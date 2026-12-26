use crate::{config::{expand,home}, vault::Vault,Result};
use std::{collections::BTreeSet, env, path::{Path,PathBuf},process::Command};

pub fn normalize_remote(url: &str) -> Option<String> {
    let url = url.trim().trim_end_matches('/');
    let (scheme_opt, host, path) = if let Some((scheme, rest)) = url.split_once("://") {
        let lower_scheme = scheme.to_ascii_lowercase();
        if !matches!(lower_scheme.as_str(), "https" | "http" | "ssh" | "git") {
            return None;
        }
        let (authority, path) = rest.split_once('/')?;
        (Some(lower_scheme), authority.rsplit('@').next()?, path)
    } else {
        let (user, rest) = url.split_once('@')?;
        if user.is_empty() || user.contains('/') {
            return None;
        }
        let (h, p) = rest.split_once(':')?;
        (None, h, p.trim_start_matches('/'))
    };
    if host.is_empty() || host.contains(['@', '\\', '/', '?', '#']) || host.chars().any(char::is_whitespace) {
        return None;
    }
    let normalized_host = if let Some(rest) = host.strip_prefix('[') {
        let (addr, tail) = rest.split_once(']')?;
        if addr.is_empty() {
            return None;
        }
        if let Some(port) = tail.strip_prefix(':') {
            if port.parse::<u16>().is_err() {
                return None;
            }
            if is_default_port(scheme_opt.as_deref(), port) {
                format!("[{}]", addr.to_ascii_lowercase())
            } else {
                format!("[{}]:{port}", addr.to_ascii_lowercase())
            }
        } else if tail.is_empty() {
            format!("[{}]", addr.to_ascii_lowercase())
        } else {
            return None;
        }
    } else if let Some((name, port)) = host.split_once(':') {
        if name.is_empty() || port.parse::<u16>().is_err() {
            return None;
        }
        if is_default_port(scheme_opt.as_deref(), port) {
            name.to_ascii_lowercase()
        } else {
            format!("{}:{port}", name.to_ascii_lowercase())
        }
    } else {
        host.to_ascii_lowercase()
    };
    let path = path.trim_end_matches('/').to_lowercase();
    let path = path.strip_suffix(".git").unwrap_or(&path);
    if path.contains(['?', '#', '\\']) || path.split('/').any(|p| p.is_empty() || matches!(p, "." | "..")) {
        return None;
    }
    Some(format!("{normalized_host}/{path}"))
}

fn is_default_port(scheme: Option<&str>, port: &str) -> bool {
    matches!(
        (scheme, port),
        (Some("ssh"), "22") | (Some("https"), "443") | (Some("http"), "80") | (Some("git"), "9418")
    )
}

#[derive(Debug,PartialEq)]
pub enum ProjectMatch {
    None,
    Matched(usize),
    Ambiguous(Vec<usize>),
}

pub struct Checkout {
    pub cwd: PathBuf,
    pub root: PathBuf,
    pub remotes: BTreeSet<String>,
}

fn git(cwd:&Path, args:&[&str]) -> Result<Option<String>> {
    let output = Command::new("git").arg("-C").arg(cwd).args(args)
        .env_remove("GIT_DIR").env_remove("GIT_WORK_TREE").env_remove("GIT_COMMON_DIR")
        .env("GIT_OPTIONAL_LOCKS","0").output();
    let output = match output {
        Ok(out) if out.status.success() => out,
        Ok(out) if out.status.code()==Some(128) && String::from_utf8_lossy(&out.stderr).contains("not a git repository") => return Ok(None),
        Ok(_) => return Err("git inspection failed".into()),
        Err(e) if e.kind()==std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("git: {e}")),
    };
    Ok(Some(String::from_utf8(output.stdout).map_err(|_|"git output is not UTF-8")?))
}

pub fn inspect(cwd:&str,detect_git:bool) -> Result<Checkout> {
    let cwd = expand(cwd)?.canonicalize().map_err(|e|format!("--cwd: {e}"))?;
    if !cwd.is_dir() || cwd.to_str().is_none() {return Err("--cwd must be a UTF-8 directory".into());}
    let mut checkout = Checkout {root:cwd.clone(),cwd,remotes:BTreeSet::new()};
    if detect_git {
        if let Some(root) = git(&checkout.cwd,&["rev-parse","--show-toplevel"])? {
            checkout.root = Path::new(root.trim_end_matches(['\r','\n'])).canonicalize().map_err(|e|e.to_string())?;
            let remotes = git(&checkout.cwd,&["remote","-v"])?.ok_or("git repository disappeared")?;
            let mut origin_remotes = BTreeSet::new();
            let mut all_remotes = BTreeSet::new();
            for line in remotes.lines() {
                if let Some((name, url)) = line.split_once('\t') {
                    if let Some(remote) = normalize_remote(url.trim_end_matches(" (fetch)").trim_end_matches(" (push)")) {
                        if name.trim() == "origin" {
                            origin_remotes.insert(remote.clone());
                        }
                        all_remotes.insert(remote);
                    }
                }
            }
            checkout.remotes = if !origin_remotes.is_empty() { origin_remotes } else { all_remotes };
        }
    }
    Ok(checkout)
}

fn codesktop() -> Result<PathBuf> {
    match env::var("CODESKTOP") {
        Ok(value) if !value.trim().is_empty() => expand(&value),
        _ => Ok(home()?.join("Codesktop")),
    }
}

pub fn portable(path:&Path) -> Result<String> {
    for (name,base) in [("$CODESKTOP",codesktop()?),("$HOME",home()?)] {
        if let Ok(base) = base.canonicalize() {
            if let Ok(rel) = path.strip_prefix(base) {
                return Ok(if rel.as_os_str().is_empty() {name.into()} else {format!("{name}/{}",rel.display())});
            }
        }
    }
    path.to_str().map(String::from).ok_or_else(||"invalid path".into())
}

fn rule_matches(rule: &str, checkout: &Checkout) -> bool {
    let trimmed = rule.trim();
    if trimmed.is_empty() {
        return false;
    }
    let identity = normalize_remote(trimmed).unwrap_or_else(|| {
        let lower = trimmed.trim_end_matches('/').to_lowercase();
        lower.strip_suffix(".git").unwrap_or(&lower).to_owned()
    });
    if checkout.remotes.contains(&identity) {
        return true;
    }
    let looks_like_path = trimmed.starts_with('/')
        || trimmed.starts_with("~/")
        || trimmed == "~"
        || trimmed.starts_with("$HOME")
        || trimmed.starts_with("$CODESKTOP")
        || trimmed.starts_with("./")
        || trimmed.starts_with("../");
    if !looks_like_path {
        return false;
    }
    let path = match trimmed {
        "$HOME" | "~" => home(),
        "$CODESKTOP" => codesktop(),
        value if value.starts_with("$CODESKTOP/") => codesktop().map(|base| base.join(value[11..].trim_start_matches('/'))),
        _ => expand(trimmed),
    };
    path.ok()
        .and_then(|p| p.canonicalize().ok())
        .is_some_and(|p| checkout.cwd.starts_with(&p) || checkout.root == p)
}

pub fn match_project(vault:&Vault,checkout:&Checkout) -> ProjectMatch {
    let matches:Vec<_> = vault.docs.iter().enumerate()
        .filter(|(_,doc)|{
            doc.active()
                && doc.kind()=="project"
                && !doc.meta.id.as_deref().is_some_and(|id| vault.is_suppressed(id))
                && doc.meta.match_rules.iter().any(|rule|rule_matches(rule,checkout))
        })
        .map(|(i,_)|i).collect();
    match matches.as_slice() {
        [] => ProjectMatch::None,
        [i] => ProjectMatch::Matched(*i),
        _ => ProjectMatch::Ambiguous(matches),
    }
}
