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
pub struct VisualAssetInfo {
    pub bytes: u64,
    pub format: &'static str,
    pub width: Option<u32>,
    pub height: Option<u32>,
}

impl VisualAssetInfo {
    pub fn is_tiny_placeholder(&self) -> bool {
        self.width
            .zip(self.height)
            .is_some_and(|(w, h)| w < 16 || h < 16)
    }

    pub fn summary(&self) -> String {
        match (self.width, self.height) {
            (Some(w), Some(h)) => format!("{} {}x{} px, {} bytes", self.format, w, h, self.bytes),
            _ => format!("{}, {} bytes", self.format, self.bytes),
        }
    }
}

pub fn inspect_visual_asset(abs_path: &Path) -> VisualAssetInfo {
    let bytes = fs::metadata(abs_path).map(|m| m.len()).unwrap_or(0);
    let data = fs::File::open(abs_path)
        .ok()
        .and_then(|f| {
            use std::io::Read;
            let mut buf = Vec::new();
            let _ = f.take(65_536).read_to_end(&mut buf);
            Some(buf)
        })
        .unwrap_or_default();

    // PNG signature + IHDR chunk.
    if data.len() >= 24
        && &data[0..8] == b"\x89PNG\r\n\x1a\n"
        && &data[12..16] == b"IHDR"
    {
        let w = u32::from_be_bytes([data[16], data[17], data[18], data[19]]);
        let h = u32::from_be_bytes([data[20], data[21], data[22], data[23]]);
        return VisualAssetInfo {
            bytes,
            format: "PNG",
            width: Some(w),
            height: Some(h),
        };
    }

    // GIF header.
    if data.len() >= 10 && (&data[0..6] == b"GIF87a" || &data[0..6] == b"GIF89a") {
        let w = u16::from_le_bytes([data[6], data[7]]) as u32;
        let h = u16::from_le_bytes([data[8], data[9]]) as u32;
        return VisualAssetInfo {
            bytes,
            format: "GIF",
            width: Some(w),
            height: Some(h),
        };
    }

    // JPEG SOF0/SOF1/SOF2 marker scan.
    if data.len() >= 4 && data[0] == 0xFF && data[1] == 0xD8 {
        let mut i = 2;
        while i + 9 < data.len() {
            if data[i] != 0xFF {
                i += 1;
                continue;
            }
            let marker = data[i + 1];
            if matches!(marker, 0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF) {
                let h = u16::from_be_bytes([data[i + 5], data[i + 6]]) as u32;
                let w = u16::from_be_bytes([data[i + 7], data[i + 8]]) as u32;
                return VisualAssetInfo {
                    bytes,
                    format: "JPEG",
                    width: Some(w),
                    height: Some(h),
                };
            }
            if marker == 0xD9 || marker == 0xDA {
                break;
            }
            let seg_len = u16::from_be_bytes([data[i + 2], data[i + 3]]) as usize;
            if seg_len < 2 {
                break;
            }
            i += 2 + seg_len;
        }
        return VisualAssetInfo {
            bytes,
            format: "JPEG",
            width: None,
            height: None,
        };
    }

    // WebP VP8X / VP8L / VP8 header.
    if data.len() >= 30 && &data[0..4] == b"RIFF" && &data[8..12] == b"WEBP" {
        if &data[12..16] == b"VP8X" {
            let w = 1 + u32::from_le_bytes([data[24], data[25], data[26], 0]);
            let h = 1 + u32::from_le_bytes([data[27], data[28], data[29], 0]);
            return VisualAssetInfo {
                bytes,
                format: "WebP",
                width: Some(w),
                height: Some(h),
            };
        }
        if &data[12..16] == b"VP8L" && data[20] == 0x2F {
            let bits = u32::from_le_bytes([data[21], data[22], data[23], data[24]]);
            let w = (bits & 0x3FFF) + 1;
            let h = ((bits >> 14) & 0x3FFF) + 1;
            return VisualAssetInfo {
                bytes,
                format: "WebP",
                width: Some(w),
                height: Some(h),
            };
        }
        if &data[12..16] == b"VP8 " && data[23..26] == [0x9D, 0x01, 0x2A] {
            let w = u16::from_le_bytes([data[26], data[27]]) as u32 & 0x3FFF;
            let h = u16::from_le_bytes([data[28], data[29]]) as u32 & 0x3FFF;
            return VisualAssetInfo {
                bytes,
                format: "WebP",
                width: Some(w),
                height: Some(h),
            };
        }
        return VisualAssetInfo {
            bytes,
            format: "WebP",
            width: None,
            height: None,
        };
    }

    VisualAssetInfo {
        bytes,
        format: "asset",
        width: None,
        height: None,
    }
}

#[derive(Debug, Clone)]
pub struct Vault {
    pub root: PathBuf,
    pub root_files: Vec<RootDoc>,
    pub index_files: Vec<RootDoc>,
    pub docs: Vec<VaultDoc>,
    pub all_md_rel_paths: Vec<String>,
    pub id_index: BTreeMap<String, Vec<usize>>,
    pub incorporated_by: BTreeMap<String, Vec<String>>,
    pub superseded_by: BTreeMap<String, Vec<String>>,
}

impl Vault {
    pub fn load(root: &Path, cfg: &VaultConfig) -> Result<Self> {
        let mut root_files = Vec::new();
        let mut index_files = Vec::new();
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
            &mut index_files,
            &mut docs,
            &mut all_md_rel_paths,
        )?;

        root_files.sort_by(|a, b| a.rel_path.cmp(&b.rel_path));
        index_files.sort_by(|a, b| a.rel_path.cmp(&b.rel_path));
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
            index_files,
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

pub fn rel_markdown_path(from_rel: &str, to_rel: &str) -> String {
    let from_norm = norm_rel(from_rel);
    let to_norm = norm_rel(to_rel);
    let from_parts: Vec<&str> = from_norm.split('/').filter(|s| !s.is_empty()).collect();
    let from_dir = if from_parts.len() > 1 {
        &from_parts[..from_parts.len() - 1]
    } else {
        &[]
    };
    let to_parts: Vec<&str> = to_norm.split('/').filter(|s| !s.is_empty()).collect();
    let mut common = 0usize;
    while common < from_dir.len() && common < to_parts.len() && from_dir[common] == to_parts[common] {
        common += 1;
    }
    let mut out = Vec::new();
    for _ in common..from_dir.len() {
        out.push("..");
    }
    out.extend_from_slice(&to_parts[common..]);
    if out.is_empty() {
        to_norm
    } else {
        out.join("/")
    }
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

pub(crate) fn is_valid_iso_date(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return false;
    }
    if !(b[0..4].iter().all(u8::is_ascii_digit)
        && b[5..7].iter().all(u8::is_ascii_digit)
        && b[8..10].iter().all(u8::is_ascii_digit))
    {
        return false;
    }
    let m: u32 = s[5..7].parse().unwrap_or(0);
    let d: u32 = s[8..10].parse().unwrap_or(0);
    (1..=12).contains(&m) && (1..=31).contains(&d)
}

fn strip_md_ext(s: &str) -> &str {
    s.strip_suffix(".md")
        .or_else(|| s.strip_suffix(".MD"))
        .unwrap_or(s)
}

fn split_iso_date_prefix(stem: &str) -> Option<(&str, &str)> {
    let b = stem.as_bytes();
    if b.len() < 12 || b[10] != b'-' || !b[..10].is_ascii() {
        return None;
    }
    let day = std::str::from_utf8(&b[..10]).ok()?;
    if !is_valid_iso_date(day) {
        return None;
    }
    let rest = stem.get(11..)?;
    if rest.is_empty() {
        return None;
    }
    Some((day, rest))
}

fn is_base36_6(s: &str) -> bool {
    s.len() == 6 && s.bytes().all(|b| b.is_ascii_digit() || b.is_ascii_lowercase())
}

pub(crate) fn path_inferred_id(
    rel: &str,
    cfg: &crate::config::VaultConfig,
    kind: &str,
) -> Option<String> {
    let rel_norm = norm_rel(rel);
    match kind {
        "core" => {
            let expected = format!("{}/CORE.md", norm_rel(&cfg.roles.me));
            (rel_norm == expected).then(|| "core".to_string())
        }
        "taste" => {
            let prefix = format!("{}/", norm_rel(&cfg.roles.me));
            let sub = rel_norm.strip_prefix(&prefix)?;
            let flat = strip_md_ext(sub).replace('/', "-");
            Some(if flat.starts_with("taste-") { flat } else { format!("taste-{flat}") })
        }
        "capability" => {
            let prefix = format!("{}/", norm_rel(&cfg.roles.env));
            let sub = rel_norm.strip_prefix(&prefix)?;
            let flat = strip_md_ext(sub).replace('/', "-");
            Some(if flat.starts_with("cap-") { flat } else { format!("cap-{flat}") })
        }
        "craft" => {
            let prefix = format!("{}/", norm_rel(&cfg.roles.craft));
            let sub = rel_norm.strip_prefix(&prefix)?;
            let flat = strip_md_ext(sub).replace('/', "-");
            Some(if flat.starts_with("craft-") { flat } else { format!("craft-{flat}") })
        }
        "project" => {
            let prefix = format!("{}/", norm_rel(&cfg.roles.projects));
            let sub = rel_norm.strip_prefix(&prefix)?;
            let (slug, rest) = sub.split_once('/')?;
            (rest == "README.md" && !slug.is_empty()).then(|| format!("proj-{slug}"))
        }
        "note" => {
            let prefix = format!("{}/", norm_rel(&cfg.roles.projects));
            let sub = rel_norm.strip_prefix(&prefix)?;
            let (slug, rest) = sub.split_once('/')?;
            if slug.is_empty() || rest == "README.md" {
                return None;
            }
            let flat = strip_md_ext(rest).replace('/', "-");
            Some(format!("note-{slug}-{flat}"))
        }
        "atom" => {
            let prefix = format!("{}/", norm_rel(&cfg.roles.atoms));
            let sub = rel_norm.strip_prefix(&prefix)?;
            if sub.contains('/') {
                return None;
            }
            let stem = strip_md_ext(sub);
            let (day, rest) = split_iso_date_prefix(stem)?;
            let (cat, after_cat) = rest.split_once('-')?;
            if !frontmatter::ALLOWED_CATEGORIES.contains(&cat) {
                return None;
            }
            let suffix = after_cat.rsplit_once('-').map(|(_, s)| s).unwrap_or(after_cat);
            if !is_base36_6(suffix) {
                return None;
            }
            Some(format!("obs-{}-{suffix}", day.replace('-', "")))
        }
        "draft" | "brief" => {
            let subdir = if kind == "draft" { "drafts" } else { "briefs" };
            let prefix = format!("{}/{subdir}/", norm_rel(&cfg.roles.workbench));
            let sub = rel_norm.strip_prefix(&prefix)?;
            if sub.contains('/') {
                return None;
            }
            let stem = strip_md_ext(sub);
            let (day, slug) = split_iso_date_prefix(stem)?;
            Some(format!("{kind}-{}-{slug}", day.replace('-', "")))
        }
        _ => None,
    }
}

pub(crate) fn infer_meta_from_path(
    rel: &str,
    role: Option<&str>,
    cfg: &crate::config::VaultConfig,
    meta: &mut DocMeta,
) {
    let rel_norm = norm_rel(rel);
    let inferred_kind: Option<&str> = match role {
        Some("me") => {
            let prefix = format!("{}/", norm_rel(&cfg.roles.me));
            rel_norm.strip_prefix(&prefix).map(|sub| {
                if sub == "CORE.md" { "core" } else { "taste" }
            })
        }
        Some("env") => Some("capability"),
        Some("craft") => Some("craft"),
        Some("projects") => {
            let prefix = format!("{}/", norm_rel(&cfg.roles.projects));
            rel_norm.strip_prefix(&prefix).and_then(|sub| {
                sub.split_once('/').map(|(_, rest)| {
                    if rest == "README.md" { "project" } else { "note" }
                })
            })
        }
        Some("atoms") => Some("atom"),
        Some("workbench") => {
            let wb = norm_rel(&cfg.roles.workbench);
            if rel_norm.starts_with(&format!("{wb}/drafts/")) {
                Some("draft")
            } else if rel_norm.starts_with(&format!("{wb}/briefs/")) {
                Some("brief")
            } else {
                None
            }
        }
        _ => None,
    };

    if meta.kind.is_none() {
        if let Some(k) = inferred_kind {
            meta.kind = Some(k.to_string());
        }
    }

    let eff_kind = meta.kind.as_deref().unwrap_or("");
    match eff_kind {
        "project" => {
            if meta.doc_type.is_none() {
                meta.doc_type = Some("repo".to_string());
            }
            if meta.status.is_none() {
                meta.status = Some("active".to_string());
            }
        }
        "atom" => {
            if meta.scope.is_none() {
                meta.scope = Some("global".to_string());
            }
            let prefix = format!("{}/", norm_rel(&cfg.roles.atoms));
            if let Some(sub) = rel_norm.strip_prefix(&prefix) {
                if !sub.contains('/') {
                    let stem = strip_md_ext(sub);
                    if let Some((day, rest)) = split_iso_date_prefix(stem) {
                        if let Some((cat, _)) = rest.split_once('-') {
                            if frontmatter::ALLOWED_CATEGORIES.contains(&cat) {
                                if meta.created.is_none() {
                                    meta.created = Some(day.to_string());
                                }
                                if meta.category.is_none() {
                                    meta.category = Some(cat.to_string());
                                }
                            }
                        }
                    }
                }
            }
        }
        "draft" | "brief" => {
            if meta.status.is_none() {
                meta.status = Some(if eff_kind == "draft" { "draft" } else { "pending-review" }.to_string());
            }
            let subdir = if eff_kind == "draft" { "drafts" } else { "briefs" };
            let prefix = format!("{}/{subdir}/", norm_rel(&cfg.roles.workbench));
            if let Some(sub) = rel_norm.strip_prefix(&prefix) {
                if !sub.contains('/') {
                    let stem = strip_md_ext(sub);
                    if let Some((day, _)) = split_iso_date_prefix(stem) {
                        if meta.created.is_none() {
                            meta.created = Some(day.to_string());
                        }
                    }
                }
            }
        }
        _ => {}
    }

    if meta.id.is_none() {
        if let Some(id) = path_inferred_id(&rel_norm, cfg, eff_kind) {
            meta.id = Some(id);
        }
    }
}

pub(crate) fn detect_role(rel: &str, cfg: &VaultConfig) -> Option<String> {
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

pub(crate) fn is_managed_index_rel(rel: &str, cfg: &VaultConfig) -> bool {
    let rel_norm = norm_rel(rel);
    if rel_norm == "INDEX.md" {
        return true;
    }
    let is_index_name = rel_norm.ends_with("/INDEX.md");
    if !is_index_name {
        return false;
    }
    [
        &cfg.roles.me,
        &cfg.roles.env,
        &cfg.roles.craft,
        &cfg.roles.projects,
    ]
    .iter()
    .any(|role_dir| is_under(&rel_norm, &norm_rel(role_dir)))
}

#[allow(clippy::too_many_arguments)]
fn walk_dir(
    root: &Path,
    dir: &Path,
    cfg: &VaultConfig,
    ignore_set: &BTreeSet<String>,
    captures_norm: &str,
    root_files: &mut Vec<RootDoc>,
    index_files: &mut Vec<RootDoc>,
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
                index_files,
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
            if is_managed_index_rel(&rel, cfg) {
                index_files.push(RootDoc {
                    rel_path: rel,
                    abs_path: path,
                    lines,
                });
                continue;
            }
            let role = detect_role(&rel, cfg);
            match frontmatter::parse(&content, cfg.budgets.frontmatter_lines) {
                Ok((mut meta, body_start)) => {
                    infer_meta_from_path(&rel, role.as_deref(), cfg, &mut meta);
                    docs.push(VaultDoc {
                        rel_path: rel,
                        abs_path: path,
                        role,
                        lines,
                        body_start,
                        meta,
                        frontmatter_error: None,
                    });
                }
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
