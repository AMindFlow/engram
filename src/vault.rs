use crate::config::VaultConfig;
use crate::frontmatter::{self, DocMeta};
use crate::Result;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct RootDoc {
    pub rel_path: String,
    pub abs_path: PathBuf,
    pub lines: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct VaultDoc {
    pub rel_path: String,
    pub abs_path: PathBuf,
    pub role: Option<String>,
    pub lines: Vec<String>,
    pub body_start: usize,
    pub meta: DocMeta,
    pub frontmatter_error: Option<String>,
}

impl VaultDoc {
    pub fn body(&self) -> String {
        if self.body_start >= self.lines.len() {
            String::new()
        } else {
            self.lines[self.body_start..].join("\n")
        }
    }

    pub fn kind(&self) -> &str {
        self.meta.kind.as_deref().unwrap_or("")
    }

    pub fn active(&self) -> bool {
        self.frontmatter_error.is_none() && !self.meta.is_inactive()
    }
}

pub fn visual_ref(vault_root: &Path, raw_rel: &str, captures_role: &str) -> Result<PathBuf> {
    let cleaned = raw_rel.trim();
    if cleaned.is_empty() {
        return Err("visual_ref must not be empty".into());
    }
    let rel_path = Path::new(cleaned);
    if rel_path.is_absolute() {
        return Err(format!("visual_ref must be vault-relative, not absolute: '{cleaned}'"));
    }
    for comp in rel_path.components() {
        if matches!(
            comp,
            std::path::Component::ParentDir
                | std::path::Component::RootDir
                | std::path::Component::Prefix(_)
        ) {
            return Err(format!("visual_ref escapes vault root: '{cleaned}'"));
        }
    }
    let captures_norm = norm_rel(captures_role);
    let rel_norm = norm_rel(cleaned);
    if !captures_norm.is_empty() && is_under(&rel_norm, &captures_norm) {
        return Err(format!(
            "visual_ref must not reference private captures directory: '{cleaned}'"
        ));
    }
    let joined = vault_root.join(rel_path);
    if !joined.is_file() {
        return Err(format!("visual_ref target file does not exist in vault: '{cleaned}'"));
    }
    let canon = fs::canonicalize(&joined)
        .map_err(|e| format!("failed to canonicalize visual_ref '{cleaned}': {e}"))?;
    let canon_root = fs::canonicalize(vault_root).unwrap_or_else(|_| vault_root.to_path_buf());
    if !canon.starts_with(&canon_root) {
        return Err(format!("visual_ref escapes vault root via symlink: '{cleaned}'"));
    }
    if !captures_norm.is_empty() {
        if let Ok(canon_rel) = canon.strip_prefix(&canon_root) {
            let canon_rel_str = norm_rel(&canon_rel.to_string_lossy());
            if is_under(&canon_rel_str, &captures_norm) {
                return Err(format!(
                    "visual_ref resolves into private captures directory: '{cleaned}'"
                ));
            }
        }
    }
    Ok(canon)
}

#[derive(Debug, Clone)]
pub struct Vault {
    pub root: PathBuf,
    pub root_files: Vec<RootDoc>,
    pub docs: Vec<VaultDoc>,
    pub all_md_rel_paths: Vec<String>,
    pub id_index: BTreeMap<String, Vec<usize>>,
    pub incorporated_by: BTreeMap<String, Vec<String>>,
    pub superseded_by: BTreeMap<String, Vec<String>>,
}

impl Vault {
    pub fn load(root: &Path, cfg: &VaultConfig) -> Result<Self> {
        let mut root_files = Vec::new();
        let mut docs = Vec::new();
        let mut all_md_rel_paths = Vec::new();
        let ignore_set = build_ignore_set(cfg);
        let captures_norm = norm_rel(&cfg.roles.captures);

        walk_dir(
            root,
            root,
            cfg,
            &ignore_set,
            &captures_norm,
            &mut root_files,
            &mut docs,
            &mut all_md_rel_paths,
        )?;

        root_files.sort_by(|a, b| a.rel_path.cmp(&b.rel_path));
        docs.sort_by(|a, b| a.rel_path.cmp(&b.rel_path));
        all_md_rel_paths.sort();

        let mut id_index: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for (idx, doc) in docs.iter().enumerate() {
            if let Some(ref id) = doc.meta.id {
                id_index.entry(id.clone()).or_default().push(idx);
            }
        }

        let mut incorporated_by: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut superseded_by: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for doc in &docs {
            if doc.meta.is_inactive() {
                continue;
            }
            let owner = doc
                .meta
                .id
                .clone()
                .unwrap_or_else(|| doc.rel_path.clone());
            for inc in &doc.meta.incorporates {
                incorporated_by.entry(inc.clone()).or_default().push(owner.clone());
            }
            for sup in &doc.meta.supersedes {
                superseded_by.entry(sup.clone()).or_default().push(owner.clone());
            }
        }

        Ok(Self {
            root: root.to_path_buf(),
            root_files,
            docs,
            all_md_rel_paths,
            id_index,
            incorporated_by,
            superseded_by,
        })
    }

    pub fn is_suppressed(&self, id: &str) -> bool {
        self.incorporated_by.contains_key(id) || self.superseded_by.contains_key(id)
    }

    pub fn find_unique(&self, id: &str) -> Option<&VaultDoc> {
        let idxs = self.id_index.get(id)?;
        if idxs.len() == 1 {
            self.docs.get(idxs[0])
        } else {
            None
        }
    }
}

pub fn norm_rel(raw: &str) -> String {
    raw.replace('\\', "/")
        .trim_matches('/')
        .to_string()
}

fn build_ignore_set(cfg: &VaultConfig) -> BTreeSet<String> {
    let mut set = BTreeSet::new();
    for fixed in [".git", ".obsidian", ".trash"] {
        set.insert(fixed.to_string());
    }
    for dir in &cfg.ignore.dirs {
        let n = norm_rel(dir);
        if !n.is_empty() {
            set.insert(n);
        }
    }
    // Always protect captures, archive, and assets from managed doc indexing.
    for role in [&cfg.roles.captures, &cfg.roles.archive, &cfg.roles.assets] {
        let n = norm_rel(role);
        if !n.is_empty() {
            set.insert(n);
        }
    }
    set
}

fn is_under(rel: &str, prefix: &str) -> bool {
    !prefix.is_empty()
        && (rel == prefix || rel.strip_prefix(prefix).is_some_and(|r| r.starts_with('/')))
}

fn detect_role(rel: &str, cfg: &VaultConfig) -> Option<String> {
    // Check more specific roles (atoms/captures) before broader prefixes.
    let mut entries = cfg.roles.entries().to_vec();
    entries.sort_by(|a, b| b.1.len().cmp(&a.1.len()));
    for (name, dir) in entries {
        if is_under(rel, &norm_rel(dir)) {
            return Some(name.to_string());
        }
    }
    None
}

#[allow(clippy::too_many_arguments)]
fn walk_dir(
    root: &Path,
    dir: &Path,
    cfg: &VaultConfig,
    ignore_set: &BTreeSet<String>,
    captures_norm: &str,
    root_files: &mut Vec<RootDoc>,
    docs: &mut Vec<VaultDoc>,
    all_md_rel_paths: &mut Vec<String>,
) -> Result<()> {
    let mut entries: Vec<_> = fs::read_dir(dir)
        .map_err(|e| format!("failed to read directory '{}': {e}", dir.display()))?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(|e| format!("failed to read directory entry in '{}': {e}", dir.display()))?;
    entries.sort_by_key(|e| e.file_name());

    for entry in entries {
        let file_type = entry
            .file_type()
            .map_err(|e| format!("failed to inspect '{}': {e}", entry.path().display()))?;
        if file_type.is_symlink() {
            continue;
        }
        let path = entry.path();
        let rel = path
            .strip_prefix(root)
            .map_err(|e| format!("path error: {e}"))?
            .to_string_lossy()
            .replace('\\', "/");

        if file_type.is_dir() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name == ".git" || name == ".obsidian" || name == ".trash" {
                continue;
            }
            if is_under(&rel, captures_norm) {
                continue;
            }
            if ignore_set.contains(&rel) || ignore_set.iter().any(|ig| is_under(&rel, ig)) {
                // Still skip ignored dirs completely (captures/archive/assets are never scanned).
                continue;
            }
            walk_dir(
                root,
                &path,
                cfg,
                ignore_set,
                captures_norm,
                root_files,
                docs,
                all_md_rel_paths,
            )?;
        } else if file_type.is_file() {
            let is_md = path
                .extension()
                .and_then(|s| s.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case("md"));
            if !is_md {
                continue;
            }
            all_md_rel_paths.push(rel.clone());
            let content = fs::read_to_string(&path)
                .map_err(|e| format!("failed to read '{}': {e}", path.display()))?;
            let lines: Vec<String> = content
                .split('\n')
                .map(|l| l.strip_suffix('\r').unwrap_or(l).to_string())
                .collect();
            if matches!(rel.as_str(), "AGENTS.md" | "CLAUDE.md" | "GEMINI.md") {
                root_files.push(RootDoc {
                    rel_path: rel,
                    abs_path: path,
                    lines,
                });
                continue;
            }
            let role = detect_role(&rel, cfg);
            match frontmatter::parse(&content, cfg.budgets.frontmatter_lines) {
                Ok((meta, body_start)) => docs.push(VaultDoc {
                    rel_path: rel,
                    abs_path: path,
                    role,
                    lines,
                    body_start,
                    meta,
                    frontmatter_error: None,
                }),
                Err(err) => docs.push(VaultDoc {
                    rel_path: rel,
                    abs_path: path,
                    role,
                    lines,
                    body_start: 0,
                    meta: DocMeta::default(),
                    frontmatter_error: Some(err),
                }),
            }
        }
    }
    Ok(())
}
