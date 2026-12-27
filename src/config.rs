use crate::{cli::Args, Result};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Deserialize, Default)]
pub struct LocalConfigFile {
    pub host: Option<String>,
    pub default_vault: Option<String>,
    #[serde(default)]
    pub vaults: BTreeMap<String, String>,
    #[serde(default)]
    pub capabilities: BTreeMap<String, toml::Value>,
}

#[derive(Debug, Clone)]
pub struct CapabilityBinding {
    pub id: String,
    pub description: Option<String>,
    pub probe: Option<String>,
    pub host: Option<String>,
    pub meta: BTreeMap<String, String>,
}

impl CapabilityBinding {
    pub fn from_toml(id: String, value: &toml::Value) -> Result<Self> {
        let table = value
            .as_table()
            .ok_or_else(|| format!("capability '{id}' must be a TOML table"))?;
        let mut description = None;
        let mut probe = None;
        let mut host = None;
        let mut meta = BTreeMap::new();
        for (k, v) in table {
            match k.as_str() {
                "description" => description = Some(redact_toml_value(k, v)),
                "probe" => probe = Some(toml_scalar_string(v)),
                "host" => host = Some(toml_scalar_string(v)),
                _ => {
                    meta.insert(k.clone(), redact_toml_value(k, v));
                }
            }
        }
        Ok(Self {
            id,
            description,
            probe,
            host,
            meta,
        })
    }

    pub fn redacted_meta(&self) -> BTreeMap<String, String> {
        self.meta
            .iter()
            .map(|(k, v)| (k.clone(), redact_text(k, v)))
            .collect()
    }
}

pub fn is_sensitive_key(key: &str) -> bool {
    let lower = key.to_ascii_lowercase();
    [
        "secret",
        "token",
        "password",
        "passwd",
        "credential",
        "private",
        "cookie",
        "bearer",
        "passphrase",
        "auth",
        "key",
    ]
    .iter()
    .any(|needle| lower.contains(needle))
}

pub fn redact_text(key: &str, value: &str) -> String {
    if is_sensitive_key(key) || crate::capture::find_secret(value) || contains_sensitive_env(value) {
        "<redacted>".to_string()
    } else {
        value.to_string()
    }
}

pub fn contains_sensitive_env(value: &str) -> bool {
    env::vars_os().any(|(k, raw)| {
        is_sensitive_key(&k.to_string_lossy())
            && raw
                .to_str()
                .is_some_and(|s| s.len() >= 4 && value.contains(s))
    })
}

fn redact_toml_value(key: &str, v: &toml::Value) -> String {
    if is_sensitive_key(key) {
        return "<redacted>".to_string();
    }
    match v {
        toml::Value::String(s) => redact_text(key, s),
        toml::Value::Integer(i) => i.to_string(),
        toml::Value::Float(f) => f.to_string(),
        toml::Value::Boolean(b) => b.to_string(),
        toml::Value::Datetime(d) => d.to_string(),
        toml::Value::Array(items) => items
            .iter()
            .map(|item| redact_toml_value(key, item))
            .collect::<Vec<_>>()
            .join(", "),
        toml::Value::Table(tbl) => {
            let inner = tbl
                .iter()
                .map(|(tk, tv)| format!("{tk} = {}", redact_toml_value(tk, tv)))
                .collect::<Vec<_>>()
                .join(", ");
            format!("{{ {inner} }}")
        }
    }
}

fn toml_scalar_string(v: &toml::Value) -> String {
    match v {
        toml::Value::String(s) => s.clone(),
        toml::Value::Integer(i) => i.to_string(),
        toml::Value::Float(f) => f.to_string(),
        toml::Value::Boolean(b) => b.to_string(),
        toml::Value::Datetime(d) => d.to_string(),
        toml::Value::Array(items) => items
            .iter()
            .map(toml_scalar_string)
            .collect::<Vec<_>>()
            .join(", "),
        toml::Value::Table(_) => v.to_string(),
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct VaultConfig {
    pub version: u32,
    #[serde(default)]
    pub roles: Roles,
    #[serde(default)]
    pub ignore: IgnoreConfig,
    #[serde(default)]
    pub budgets: Budgets,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Roles {
    #[serde(default = "default_atoms")]
    pub atoms: String,
    #[serde(default = "default_captures")]
    pub captures: String,
    #[serde(default = "default_me")]
    pub me: String,
    #[serde(default = "default_env")]
    pub env: String,
    #[serde(default = "default_craft")]
    pub craft: String,
    #[serde(default = "default_projects")]
    pub projects: String,
    #[serde(default = "default_workbench")]
    pub workbench: String,
    #[serde(default = "default_archive")]
    pub archive: String,
    #[serde(default = "default_assets")]
    pub assets: String,
}

impl Default for Roles {
    fn default() -> Self {
        Self {
            atoms: default_atoms(),
            captures: default_captures(),
            me: default_me(),
            env: default_env(),
            craft: default_craft(),
            projects: default_projects(),
            workbench: default_workbench(),
            archive: default_archive(),
            assets: default_assets(),
        }
    }
}

impl Roles {
    pub fn entries(&self) -> [(&'static str, &str); 9] {
        [
            ("atoms", &self.atoms),
            ("captures", &self.captures),
            ("me", &self.me),
            ("env", &self.env),
            ("craft", &self.craft),
            ("projects", &self.projects),
            ("workbench", &self.workbench),
            ("archive", &self.archive),
            ("assets", &self.assets),
        ]
    }
}

fn default_atoms() -> String { "00-inbox/atoms".into() }
fn default_captures() -> String { "00-inbox/captures".into() }
fn default_me() -> String { "10-me".into() }
fn default_env() -> String { "20-env".into() }
fn default_craft() -> String { "30-craft".into() }
fn default_projects() -> String { "40-projects".into() }
fn default_workbench() -> String { "50-workbench".into() }
fn default_archive() -> String { "90-archive".into() }
fn default_assets() -> String { "99-assets".into() }

#[derive(Debug, Clone, Deserialize)]
pub struct IgnoreConfig {
    #[serde(default = "default_ignore_dirs")]
    pub dirs: Vec<String>,
}

impl Default for IgnoreConfig {
    fn default() -> Self {
        Self { dirs: default_ignore_dirs() }
    }
}

fn default_ignore_dirs() -> Vec<String> {
    vec![
        ".obsidian".into(),
        ".trash".into(),
        ".git".into(),
        "00-inbox/captures".into(),
        "90-archive".into(),
        "99-assets".into(),
    ]
}

#[derive(Debug, Clone, Deserialize)]
pub struct Budgets {
    #[serde(default = "default_core_lines")]
    pub core_lines: usize,
    #[serde(default = "default_core_chars")]
    pub core_chars: usize,
    #[serde(default = "default_doc_lines")]
    pub doc_lines: usize,
    #[serde(default = "default_atom_lines")]
    pub atom_lines: usize,
    #[serde(default = "default_frontmatter_lines")]
    pub frontmatter_lines: usize,
    #[serde(default = "default_context_chars")]
    pub default_context_chars: usize,
}

impl Default for Budgets {
    fn default() -> Self {
        Self {
            core_lines: default_core_lines(),
            core_chars: default_core_chars(),
            doc_lines: default_doc_lines(),
            atom_lines: default_atom_lines(),
            frontmatter_lines: default_frontmatter_lines(),
            default_context_chars: default_context_chars(),
        }
    }
}

fn default_core_lines() -> usize { 60 }
fn default_core_chars() -> usize { 2400 }
fn default_doc_lines() -> usize { 150 }
fn default_atom_lines() -> usize { 100 }
fn default_frontmatter_lines() -> usize { 20 }
fn default_context_chars() -> usize { 28000 }

#[derive(Debug, Clone)]
pub struct ResolvedConfig {
    pub host: String,
    pub config_path: Option<PathBuf>,
    pub config_exists: bool,
    pub vault_root: PathBuf,
    pub vault_config: VaultConfig,
    pub capabilities: BTreeMap<String, CapabilityBinding>,
}

pub fn home() -> Result<PathBuf> {
    home_dir().ok_or_else(|| "HOME environment variable is not set".to_string())
}

pub fn expand(raw: &str) -> Result<PathBuf> {
    let expanded = expand_path_vars(raw);
    if expanded.is_empty() {
        return Err("empty path".to_string());
    }
    Ok(PathBuf::from(expanded))
}

pub fn home_dir() -> Option<PathBuf> {
    env::var_os("HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

fn expand_home_only(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Some(home) = home_dir() {
        let home_str = home.to_string_lossy();
        if trimmed == "~" || trimmed == "$HOME" {
            return home_str.into_owned();
        }
        if let Some(rest) = trimmed.strip_prefix("~/") {
            return format!("{home_str}/{rest}");
        }
        if let Some(rest) = trimmed.strip_prefix("$HOME/") {
            return format!("{home_str}/{rest}");
        }
    }
    trimmed.to_string()
}

pub fn codesktop_dir() -> Option<PathBuf> {
    if let Some(val) = env::var_os("CODESKTOP").filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(expand_home_only(&val.to_string_lossy())));
    }
    home_dir().map(|h| h.join("Codesktop"))
}

pub fn expand_path_vars(raw: &str) -> String {
    let trimmed = raw.trim();
    let home_expanded = expand_home_only(trimmed);
    if home_expanded != trimmed {
        return home_expanded;
    }
    if let Some(code) = codesktop_dir() {
        let code_str = code.to_string_lossy();
        if trimmed == "$CODESKTOP" {
            return code_str.into_owned();
        }
        if let Some(rest) = trimmed.strip_prefix("$CODESKTOP/") {
            return format!("{code_str}/{rest}");
        }
    }
    trimmed.to_string()
}

pub(crate) fn resolve(args: &Args) -> Result<ResolvedConfig> {
    let explicit_cfg = args
        .get("--config")
        .map(str::to_string)
        .or_else(|| env::var("ENGRAM_CONFIG").ok().filter(|s| !s.trim().is_empty()));

    let (config_path, config_is_explicit) = match explicit_cfg {
        Some(raw) => (Some(PathBuf::from(expand_path_vars(&raw))), true),
        None => (home_dir().map(|h| h.join(".config/engram/config.toml")), false),
    };

    let (local_cfg, config_exists) = match &config_path {
        Some(path) if path.is_file() => {
            let raw = fs::read_to_string(path)
                .map_err(|e| format!("failed to read config '{}': {e}", path.display()))?;
            let parsed: LocalConfigFile = toml::from_str(&raw)
                .map_err(|e| format!("invalid TOML in config '{}': {e}", path.display()))?;
            (parsed, true)
        }
        Some(path) if config_is_explicit => {
            return Err(format!("config file not found: {}", path.display()));
        }
        _ => (LocalConfigFile::default(), false),
    };

    let vault_spec = args
        .get("--vault")
        .map(str::to_string)
        .or_else(|| env::var("ENGRAM_VAULT").ok().filter(|s| !s.trim().is_empty()))
        .or_else(|| local_cfg.default_vault.clone().filter(|s| !s.trim().is_empty()))
        .ok_or_else(|| {
            "cannot resolve vault: pass --vault, set ENGRAM_VAULT, or configure default_vault in ~/.config/engram/config.toml".to_string()
        })?;

    let raw_vault_path = local_cfg
        .vaults
        .get(&vault_spec)
        .cloned()
        .unwrap_or(vault_spec);
    let expanded_vault = PathBuf::from(expand_path_vars(&raw_vault_path));
    if !expanded_vault.is_dir() {
        return Err(format!(
            "vault directory does not exist: {}",
            expanded_vault.display()
        ));
    }
    let vault_root = fs::canonicalize(&expanded_vault)
        .map_err(|e| format!("failed to canonicalize vault '{}': {e}", expanded_vault.display()))?;

    let vault_toml_path = vault_root.join("engram.toml");
    if !vault_toml_path.is_file() {
        return Err(format!(
            "missing engram.toml in vault '{}' (run `engram init --target <dir> --allow-nonempty`)",
            vault_root.display()
        ));
    }
    let vault_config = load_vault_config(&vault_toml_path)?;

    let mut capabilities = BTreeMap::new();
    for (id, value) in &local_cfg.capabilities {
        capabilities.insert(id.clone(), CapabilityBinding::from_toml(id.clone(), value)?);
    }

    let host = local_cfg
        .host
        .filter(|s| !s.trim().is_empty())
        .or_else(|| env::var("HOSTNAME").ok().filter(|s| !s.trim().is_empty()))
        .or_else(|| env::var("HOST").ok().filter(|s| !s.trim().is_empty()))
        .unwrap_or_else(|| "local".to_string());

    Ok(ResolvedConfig {
        host,
        config_path,
        config_exists,
        vault_root,
        vault_config,
        capabilities,
    })
}

pub fn load_vault_config(path: &Path) -> Result<VaultConfig> {
    let raw = fs::read_to_string(path)
        .map_err(|e| format!("failed to read '{}': {e}", path.display()))?;
    let cfg: VaultConfig = toml::from_str(&raw)
        .map_err(|e| format!("invalid TOML in '{}': {e}", path.display()))?;
    if cfg.version != 1 {
        return Err(format!(
            "unsupported engram.toml version {} in '{}' (expected 1)",
            cfg.version,
            path.display()
        ));
    }
    for (role, rel) in cfg.roles.entries() {
        let cleaned = rel.trim();
        let p = Path::new(cleaned);
        if cleaned.is_empty()
            || p.is_absolute()
            || p.components().any(|c| {
                matches!(
                    c,
                    std::path::Component::ParentDir
                        | std::path::Component::RootDir
                        | std::path::Component::Prefix(_)
                )
            })
        {
            return Err(format!(
                "invalid role path for '{role}' in '{}': '{rel}' (must be relative inside vault)",
                path.display()
            ));
        }
    }
    Ok(cfg)
}
