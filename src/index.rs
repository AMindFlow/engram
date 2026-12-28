use crate::bind::{check_safe_existing_file, detect_fence_open, is_chinese_lang};
use crate::capture::{encode_md_destination, escape_md_label, validate_text_field, write_doc};
use crate::cli::Args;
use crate::config::{ResolvedConfig, VaultConfig};
use crate::init::extract_global_vault_language;
use crate::vault::{norm_rel, Vault, VaultDoc};
use crate::Result;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

pub(crate) const INDEX_START: &str = "<!-- engram:index:start -->";
pub(crate) const INDEX_END: &str = "<!-- engram:index:end -->";

pub(crate) fn find_index_marker_pair(lines: &[String]) -> Result<Option<(usize, usize)>> {
    let mut fence: Option<(char, usize)> = None;
    let mut starts = Vec::new();
    let mut ends = Vec::new();
    for (idx, line) in lines.iter().enumerate() {
        if let Some((fc, flen)) = fence {
            let trimmed = line.trim_start_matches(' ');
            if line.len() - trimmed.len() <= 3 {
                let run = trimmed.chars().take_while(|&c| c == fc).count();
                if run >= flen && trimmed[run..].trim().is_empty() {
                    fence = None;
                }
            }
            continue;
        }
        if let Some(open) = detect_fence_open(line) {
            fence = Some(open);
            continue;
        }
        let trimmed = line.trim();
        if trimmed == INDEX_START {
            starts.push(idx);
        } else if trimmed == INDEX_END {
            ends.push(idx);
        }
    }
    match (starts.len(), ends.len()) {
        (0, 0) => Ok(None),
        (1, 1) if starts[0] < ends[0] => Ok(Some((starts[0], ends[0]))),
        _ => Err(
            "malformed or ambiguous engram index markers (expected one ordered standalone start/end pair outside code fences)"
                .into(),
        ),
    }
}

fn doc_is_listed(doc: &VaultDoc, vault: &Vault) -> bool {
    doc.active()
        && !doc
            .meta
            .id
            .as_deref()
            .is_some_and(|id| vault.is_suppressed(id))
}

fn join_rel(dir: &str, name: &str) -> String {
    if dir.is_empty() {
        name.to_string()
    } else {
        format!("{dir}/{name}")
    }
}

fn stem_of(file_name: &str) -> &str {
    file_name
        .strip_suffix(".md")
        .or_else(|| file_name.strip_suffix(".MD"))
        .unwrap_or(file_name)
}

fn format_doc_line(doc: &VaultDoc, file_name: &str) -> String {
    let label = escape_md_label(stem_of(file_name));
    let dest = encode_md_destination(file_name);
    let summary = doc
        .meta
        .summary
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let mut line = match summary {
        Some(s) => format!("- [{label}]({dest}) — {s}"),
        None => format!("- [{label}]({dest})"),
    };
    if matches!(
        doc.kind(),
        "taste" | "capability" | "craft" | "note"
    ) && !doc.meta.read_when.is_empty()
    {
        let triggers = doc
            .meta
            .read_when
            .iter()
            .map(|t| t.trim())
            .filter(|t| !t.is_empty())
            .collect::<Vec<_>>()
            .join("; ");
        if !triggers.is_empty() {
            line.push_str(&format!(" | read_when: {triggers}"));
        }
    }
    line
}

fn curated_roles(cfg: &VaultConfig) -> [(&'static str, String); 4] {
    [
        ("me", norm_rel(&cfg.roles.me)),
        ("env", norm_rel(&cfg.roles.env)),
        ("craft", norm_rel(&cfg.roles.craft)),
        ("projects", norm_rel(&cfg.roles.projects)),
    ]
}

fn collect_active_docs_by_dir<'a>(
    vault: &'a Vault,
    cfg: &VaultConfig,
) -> (BTreeMap<String, Vec<(String, &'a VaultDoc)>>, BTreeSet<String>) {
    let mut by_dir: BTreeMap<String, Vec<(String, &VaultDoc)>> = BTreeMap::new();
    let mut dirs_with_active: BTreeSet<String> = BTreeSet::new();
    let roles = curated_roles(cfg);

    for doc in &vault.docs {
        if !doc_is_listed(doc, vault) {
            continue;
        }
        let rel = norm_rel(&doc.rel_path);
        let in_curated = roles.iter().any(|(_, r)| {
            !r.is_empty() && rel.strip_prefix(r).is_some_and(|rest| rest.starts_with('/'))
        });
        if !in_curated {
            continue;
        }
        if matches!(doc.kind(), "atom" | "draft" | "brief") {
            continue;
        }
        let (dir, name) = match rel.rsplit_once('/') {
            Some((d, n)) => (d.to_string(), n.to_string()),
            None => continue,
        };
        by_dir.entry(dir.clone()).or_default().push((name, doc));
        let mut cursor = dir.as_str();
        loop {
            dirs_with_active.insert(cursor.to_string());
            match cursor.rsplit_once('/') {
                Some((parent, _)) => cursor = parent,
                None => break,
            }
        }
    }
    for entries in by_dir.values_mut() {
        entries.sort_by(|a, b| {
            let rank = |name: &str| match name {
                "CORE.md" | "README.md" => 0u8,
                _ => 1u8,
            };
            rank(&a.0).cmp(&rank(&b.0)).then_with(|| a.0.cmp(&b.0))
        });
    }
    (by_dir, dirs_with_active)
}

/// Returns expected managed-block inner lines (excluding start/end marker lines)
/// for every required managed `INDEX.md` path (excluding the static root `INDEX.md`).
pub(crate) fn expected_indexes(vault: &Vault, cfg: &VaultConfig) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let is_zh = is_chinese_lang(extract_global_vault_language(&vault.root_files).as_deref());
    let idx_label = if is_zh { "目录" } else { "index" };
    let (by_dir, dirs_with_active) = collect_active_docs_by_dir(vault, cfg);
    let roles = curated_roles(cfg);
    let projects_dir = norm_rel(&cfg.roles.projects);

    let mut required_dirs: BTreeSet<String> = BTreeSet::new();
    for (role, rdir) in &roles {
        required_dirs.insert(rdir.clone());
        let prefix = format!("{rdir}/");
        for dir in &dirs_with_active {
            if !dir.starts_with(&prefix) {
                continue;
            }
            if *role == "projects" && dir.matches('/').count() == projects_dir.matches('/').count() + 1 {
                let has_peer_note = by_dir.get(dir).is_some_and(|docs| {
                    docs.iter().any(|(name, d)| name != "README.md" && d.kind() != "project")
                });
                let has_active_child_dir = {
                    let sub_prefix = format!("{dir}/");
                    dirs_with_active.iter().any(|other| other.starts_with(&sub_prefix))
                };
                if has_peer_note || has_active_child_dir {
                    required_dirs.insert(dir.clone());
                }
            } else {
                required_dirs.insert(dir.clone());
            }
        }
    }

    // Keep already-existing managed INDEX.md files under curated roles in sync even if emptied.
    for idx_doc in &vault.index_files {
        let rel = norm_rel(&idx_doc.rel_path);
        if rel == "INDEX.md" {
            continue;
        }
        if let Some((dir, _)) = rel.rsplit_once('/') {
            required_dirs.insert(dir.to_string());
        }
    }

    for dir in &required_dirs {
        let index_rel = join_rel(dir, "INDEX.md");
        let mut lines = Vec::new();
        let dir_prefix = format!("{dir}/");

        if dir == &projects_dir {
            let mut slugs: BTreeSet<String> = BTreeSet::new();
            for d in &dirs_with_active {
                if let Some(rest) = d.strip_prefix(&dir_prefix) {
                    if let Some(slug) = rest.split('/').next() {
                        if !slug.is_empty() {
                            slugs.insert(slug.to_string());
                        }
                    }
                }
            }
            for slug in slugs {
                let proj_subdir = join_rel(dir, &slug);
                let has_proj_index = required_dirs.contains(&proj_subdir);
                let readme_entry = by_dir
                    .get(&proj_subdir)
                    .and_then(|docs| docs.iter().find(|(n, _)| n == "README.md"));
                let label = escape_md_label(&slug);
                if let Some((_, doc)) = readme_entry {
                    let dest = encode_md_destination(&format!("{slug}/README.md"));
                    let summary = doc
                        .meta
                        .summary
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty());
                    let mut line = match summary {
                        Some(s) => format!("- [{label}]({dest}) — {s}"),
                        None => format!("- [{label}]({dest})"),
                    };
                    if has_proj_index {
                        let idx_dest = encode_md_destination(&format!("{slug}/INDEX.md"));
                        line.push_str(&format!(" · [{idx_label}]({idx_dest})"));
                    }
                    lines.push(line);
                } else if has_proj_index {
                    let idx_dest = encode_md_destination(&format!("{slug}/INDEX.md"));
                    lines.push(format!("- [{label}/]({idx_dest})"));
                }
            }
        } else {
            if let Some(docs) = by_dir.get(dir) {
                for (name, doc) in docs {
                    lines.push(format_doc_line(doc, name));
                }
            }
            let mut child_dirs: BTreeSet<String> = BTreeSet::new();
            for other in &dirs_with_active {
                if let Some(rest) = other.strip_prefix(&dir_prefix) {
                    if let Some(child) = rest.split('/').next() {
                        if !child.is_empty() {
                            let child_full = join_rel(dir, child);
                            if required_dirs.contains(&child_full) {
                                child_dirs.insert(child.to_string());
                            }
                        }
                    }
                }
            }
            for child in child_dirs {
                let label = escape_md_label(&format!("{child}/"));
                let dest = encode_md_destination(&format!("{child}/INDEX.md"));
                lines.push(format!("- [{label}]({dest})"));
            }
        }

        out.insert(index_rel, lines.join("\n"));
    }

    out
}

pub(crate) fn extract_index_block(lines: &[String]) -> Result<Option<String>> {
    let Some((start, end)) = find_index_marker_pair(lines)? else {
        return Ok(None);
    };
    let inner = if start + 1 >= end {
        String::new()
    } else {
        lines[start + 1..end].join("\n")
    };
    Ok(Some(inner.trim_matches('\n').to_string()))
}

/// Returns populated managed INDEX.md paths (excluding root INDEX.md and empty dirs).
pub(crate) fn populated_index_paths(vault: &Vault, cfg: &VaultConfig) -> Vec<String> {
    let expected = expected_indexes(vault, cfg);
    expected
        .into_iter()
        .filter(|(_, body)| !body.trim().is_empty())
        .map(|(path, _)| path)
        .collect()
}

pub(crate) fn root_index_content(cfg: &VaultConfig, is_zh: bool) -> String {
    let me = norm_rel(&cfg.roles.me);
    let env = norm_rel(&cfg.roles.env);
    let craft = norm_rel(&cfg.roles.craft);
    let projects = norm_rel(&cfg.roles.projects);
    if is_zh {
        format!(
            "# 知识库总索引\n\n按目录浏览本知识库（本页仅作人工导航，不会自动塞进对话上下文）。\n\n- [个人与偏好 ({me})]({}/INDEX.md)\n- [本机与工具环境 ({env})]({}/INDEX.md)\n- [可复用经验 ({craft})]({}/INDEX.md)\n- [项目笔记 ({projects})]({}/INDEX.md)\n",
            encode_md_destination(&me),
            encode_md_destination(&env),
            encode_md_destination(&craft),
            encode_md_destination(&projects),
        )
    } else {
        format!(
            "# Vault Index\n\nBrowse curated knowledge by directory (navigation only; never auto-injected into agent context).\n\n- [Profile & Taste ({me})]({}/INDEX.md)\n- [Environment & Capabilities ({env})]({}/INDEX.md)\n- [Reusable Craft ({craft})]({}/INDEX.md)\n- [Projects ({projects})]({}/INDEX.md)\n",
            encode_md_destination(&me),
            encode_md_destination(&env),
            encode_md_destination(&craft),
            encode_md_destination(&projects),
        )
    }
}

fn domain_index_parts(dir: &str, cfg: &VaultConfig, is_zh: bool) -> (String, String, String) {
    let me = norm_rel(&cfg.roles.me);
    let env = norm_rel(&cfg.roles.env);
    let craft = norm_rel(&cfg.roles.craft);
    let projects = norm_rel(&cfg.roles.projects);

    if dir == me {
        if is_zh {
            (
                "个人与偏好".to_string(),
                "跨项目的身份、沟通习惯、视觉审美与日常工作方式。".to_string(),
                "常用槽位：`CORE.md`（身份与角色 / 沟通与交付 / 边界与语言）、`taste-*.md`、`habits-*.md`（有真实内容时再创建）。".to_string(),
            )
        } else {
            (
                "Profile & Taste".to_string(),
                "Cross-project identity, communication contract, visual taste, and working habits.".to_string(),
                "Canonical slots: `CORE.md` (Identity & Role / Communication & Delivery / Working Boundaries & Language), `taste-*.md`, `habits-*.md` (create only when evidence exists).".to_string(),
            )
        }
    } else if dir == env {
        if is_zh {
            (
                "本机与工具环境".to_string(),
                "主力机、工具链、远端实例与跨项目环境边界（不含密钥或私人连接参数）。".to_string(),
                "常用槽位：`local-machine.md`、`toolchains.md`、`remote-hosts.md`、`<capability>.md`（有真实内容时再创建）。".to_string(),
            )
        } else {
            (
                "Environment & Capabilities".to_string(),
                "Local host facts, toolchains, remote hosts, and non-secret capability notes.".to_string(),
                "Canonical slots: `local-machine.md`, `toolchains.md`, `remote-hosts.md`, `<capability>.md` (create only when evidence exists).".to_string(),
            )
        }
    } else if dir == craft {
        if is_zh {
            (
                "可复用经验".to_string(),
                "跨项目通用的踩坑记录、排障思路与已验证做法。".to_string(),
                "按主题拆分为 `<topic>.md` 或 `<domain>/<topic>.md`；每篇写清 `read_when` 触发条件与排除边界。".to_string(),
            )
        } else {
            (
                "Reusable Craft".to_string(),
                "Cross-project pitfalls, diagnostic paths, and verified engineering lessons.".to_string(),
                "Split by topic as `<topic>.md` or `<domain>/<topic>.md`, each with explicit `read_when` triggers.".to_string(),
            )
        }
    } else if dir == projects {
        if is_zh {
            (
                "项目笔记".to_string(),
                "各项目的个人视角概览、偏好取舍与本机验证边界（新开发者改动代码必需的规格放进代码仓库）。".to_string(),
                "常用结构：`<slug>/README.md`；当确有独立检索价值时再拆 `decisions.md`、`verification.md` 或 `<topic>.md`。".to_string(),
            )
        } else {
            (
                "Projects".to_string(),
                "Owner-facing project overlays, personal trade-offs, and local verification gaps (repo-required specs live in the repo).".to_string(),
                "Structure: `<slug>/README.md`; split `decisions.md`, `verification.md`, or `<topic>.md` only when independently useful.".to_string(),
            )
        }
    } else {
        let name = dir.rsplit('/').next().unwrap_or(dir).to_string();
        if is_zh {
            (
                name,
                String::new(),
                "目录索引（由 CLI 同步受管区块，区块外手写说明会完整保留）。".to_string(),
            )
        } else {
            (
                name,
                String::new(),
                "Directory index (CLI maintains the bounded block; prose outside markers is preserved).".to_string(),
            )
        }
    }
}

fn domain_index_scaffold(dir: &str, cfg: &VaultConfig, is_zh: bool) -> String {
    let (title, purpose, footer) = domain_index_parts(dir, cfg, is_zh);
    let mut s = format!("# {title}\n");
    if !purpose.is_empty() {
        s.push_str(&format!("\n{purpose}\n"));
    }
    s.push_str(&format!("\n{INDEX_START}\n{INDEX_END}\n"));
    if !footer.is_empty() {
        s.push_str(&format!("\n{footer}\n"));
    }
    s
}

/// Exact untouched `0.0.15`-`0.0.16` scaffold layout (footer/hints above markers).
fn legacy_domain_index_scaffold(dir: &str, cfg: &VaultConfig, is_zh: bool) -> String {
    let (title, purpose, footer) = domain_index_parts(dir, cfg, is_zh);
    let mut s = if !purpose.is_empty() {
        format!("# {title}\n\n{purpose}\n\n{footer}\n")
    } else {
        format!("# {title}\n\n{footer}\n")
    };
    s.push_str(&format!("\n{INDEX_START}\n{INDEX_END}\n"));
    s
}

pub(crate) fn init_indexes(
    root: &Path,
    cfg: &VaultConfig,
    is_zh: bool,
    created: &mut Vec<String>,
    skipped: &mut Vec<String>,
) -> Result<()> {
    let mut files = vec![("INDEX.md".to_string(), root_index_content(cfg, is_zh))];
    for (_, dir) in curated_roles(cfg) {
        files.push((join_rel(&dir, "INDEX.md"), domain_index_scaffold(&dir, cfg, is_zh)));
    }
    for (rel, content) in files {
        let rel_path = Path::new(&rel);
        if check_safe_existing_file(root, rel_path)? {
            skipped.push(rel);
            continue;
        }
        write_doc(root, rel_path, "index", &content, false, None)?;
        created.push(rel);
    }
    Ok(())
}

fn replace_index_block(existing: &str, block_inner: &str) -> Result<String> {
    let new_block = if block_inner.is_empty() {
        format!("{INDEX_START}\n{INDEX_END}\n")
    } else {
        format!("{INDEX_START}\n{block_inner}\n{INDEX_END}\n")
    };
    if let Some((prefix, _, suffix)) = split_exact_index_markers(existing)? {
        Ok(format!("{prefix}{new_block}{suffix}"))
    } else {
        let trimmed = existing.trim_end();
        if trimmed.is_empty() {
            Ok(new_block)
        } else {
            Ok(format!("{trimmed}\n\n{new_block}"))
        }
    }
}

pub(crate) fn sync_vault_indexes(cfg: &ResolvedConfig) -> Result<Vec<String>> {
    sync_vault_indexes_with_protected(cfg, None)
}

fn split_exact_index_markers(existing: &str) -> Result<Option<(&str, &str, &str)>> {
    let lines: Vec<String> = existing
        .split('\n')
        .map(|l| l.strip_suffix('\r').unwrap_or(l).to_string())
        .collect();
    let Some((start, end)) = find_index_marker_pair(&lines)? else {
        return Ok(None);
    };
    let mut offsets = Vec::with_capacity(lines.len() + 1);
    offsets.push(0usize);
    for (i, byte) in existing.bytes().enumerate() {
        if byte == b'\n' {
            offsets.push(i + 1);
        }
    }
    let start_pos = offsets[start];
    let inner_start = offsets.get(start + 1).copied().unwrap_or(existing.len());
    let end_line_start = offsets[end];
    let end_line_end = offsets.get(end + 1).copied().unwrap_or(existing.len());
    Ok(Some((
        &existing[..start_pos],
        &existing[inner_start..end_line_start],
        &existing[end_line_end..],
    )))
}

fn maybe_upgrade_or_localize_scaffold(
    existing: &str,
    dir: &str,
    cfg: &VaultConfig,
    target_is_zh: bool,
    lang_confirmed: bool,
) -> Result<Option<String>> {
    let Some((prefix, inner, suffix)) = split_exact_index_markers(existing)? else {
        return Ok(None);
    };
    let candidates: Vec<String> = if lang_confirmed {
        vec![
            domain_index_scaffold(dir, cfg, !target_is_zh),
            legacy_domain_index_scaffold(dir, cfg, target_is_zh),
            legacy_domain_index_scaffold(dir, cfg, !target_is_zh),
        ]
    } else {
        // While language is TBD, only upgrade untouched English 0.0.15-0.0.16 layout in place.
        vec![legacy_domain_index_scaffold(dir, cfg, false)]
    };
    let matched = candidates.iter().any(|cand| {
        matches!(
            split_exact_index_markers(cand),
            Ok(Some((cand_prefix, _, cand_suffix))) if prefix == cand_prefix && suffix == cand_suffix
        )
    });
    if matched {
        let dest_is_zh = if lang_confirmed { target_is_zh } else { false };
        let target_scaffold = domain_index_scaffold(dir, cfg, dest_is_zh);
        let Some((target_prefix, _, target_suffix)) = split_exact_index_markers(&target_scaffold)? else {
            return Ok(None);
        };
        return Ok(Some(format!(
            "{target_prefix}{INDEX_START}\n{inner}{INDEX_END}\n{target_suffix}"
        )));
    }
    Ok(None)
}

pub(crate) fn sync_vault_indexes_with_protected(
    cfg: &ResolvedConfig,
    protected: Option<&Path>,
) -> Result<Vec<String>> {
    let vault = Vault::load(&cfg.vault_root, &cfg.vault_config)?;
    let global_lang = extract_global_vault_language(&vault.root_files);
    let is_zh = is_chinese_lang(global_lang.as_deref());
    let lang_confirmed = global_lang.is_some();
    let expected = expected_indexes(&vault, &cfg.vault_config);
    let mut updated = Vec::new();
    let canon_root = cfg
        .vault_root
        .canonicalize()
        .map_err(|e| format!("vault root: {e}"))?;
    let is_protected = |rel: &Path| -> bool {
        let Some(prot) = protected else {
            return false;
        };
        let joined = canon_root.join(rel);
        let parent_canon = joined
            .parent()
            .and_then(|p| p.canonicalize().ok())
            .unwrap_or_else(|| joined.parent().unwrap_or(&canon_root).to_path_buf());
        canon_root.starts_with(prot) || parent_canon.starts_with(prot)
    };

    // Ensure root INDEX.md exists; localize ONLY when language is confirmed and file matches untouched default byte-for-byte.
    let root_rel = Path::new("INDEX.md");
    if !is_protected(root_rel) {
        let root_exists = check_safe_existing_file(&cfg.vault_root, root_rel)?;
        if !root_exists {
            let root_content = root_index_content(&cfg.vault_config, is_zh);
            validate_text_field("generated INDEX.md", &root_content)?;
            write_doc(&cfg.vault_root, root_rel, "index", &root_content, false, protected)?;
            updated.push("INDEX.md".to_string());
        } else if lang_confirmed {
            let existing = fs::read_to_string(cfg.vault_root.join(root_rel))
                .map_err(|e| format!("failed to read 'INDEX.md': {e}"))?;
            let other_default = root_index_content(&cfg.vault_config, !is_zh);
            if existing == other_default {
                let target_default = root_index_content(&cfg.vault_config, is_zh);
                validate_text_field("generated INDEX.md", &target_default)?;
                write_doc(&cfg.vault_root, root_rel, "index", &target_default, true, protected)?;
                updated.push("INDEX.md".to_string());
            }
        }
    }

    for (rel, block_inner) in expected {
        let rel_path = Path::new(&rel);
        if is_protected(rel_path) {
            eprintln!("engram: warning: skipped updating '{rel}' inside protected checkout");
            continue;
        }
        let dir = rel.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
        let exists = check_safe_existing_file(&cfg.vault_root, rel_path)?;
        let next_content = if exists {
            let existing = fs::read_to_string(cfg.vault_root.join(rel_path))
                .map_err(|e| format!("failed to read '{rel}': {e}"))?;
            let base = maybe_upgrade_or_localize_scaffold(
                &existing,
                dir,
                &cfg.vault_config,
                is_zh,
                lang_confirmed,
            )?
            .unwrap_or_else(|| existing.clone());
            let replaced = replace_index_block(&base, &block_inner)?;
            if replaced == existing {
                continue;
            }
            replaced
        } else {
            let scaffold = domain_index_scaffold(dir, &cfg.vault_config, is_zh);
            replace_index_block(&scaffold, &block_inner)?
        };
        validate_text_field(&format!("generated {rel}"), &next_content)?;
        write_doc(&cfg.vault_root, rel_path, "index", &next_content, exists, protected)?;
        updated.push(rel);
    }

    Ok(updated)
}

pub(crate) fn run(_args: &Args, cfg: &ResolvedConfig) -> Result<u8> {
    let updated = sync_vault_indexes(cfg)?;
    if updated.is_empty() {
        println!("indexes: up to date");
    } else {
        println!("indexes updated ({}): {}", updated.len(), updated.join(", "));
    }
    Ok(0)
}
