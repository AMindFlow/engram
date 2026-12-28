use crate::{
    bind::{check_safe_existing_file, detect_fence_open, merge_unique},
    capture::{
        date, escape_md_label, list, resolve_related_links, validate_text_field, write_doc,
    },
    cli::Args,
    config::{expand_path_vars, ResolvedConfig},
    frontmatter::{parse, quote_yaml_scalar},
    vault::Vault,
    Result,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
    time::SystemTime,
};

pub(crate) fn is_related_heading(trimmed: &str) -> bool {
    let t = trimmed.trim_end();
    t.eq_ignore_ascii_case("## Related")
        || t.eq_ignore_ascii_case("## Related Notes")
        || t.eq_ignore_ascii_case("## Related Reading")
        || t == "## 相关"
        || t == "## 相关笔记"
        || t == "## 相关文档"
        || t == "## 相关链接"
}

fn is_valid_related_heading(line: &str) -> bool {
    let trimmed = line.trim_start_matches(' ');
    if line.len() - trimmed.len() > 3 || line.starts_with('\t') {
        return false;
    }
    is_related_heading(trimmed)
}

fn is_top_level_heading(line: &str) -> bool {
    let trimmed = line.trim_start_matches(' ');
    if line.len() - trimmed.len() > 3 || line.starts_with('\t') {
        return false;
    }
    trimmed.starts_with("# ") || trimmed.starts_with("## ")
}

fn analyze_body_structure(body: &str) -> Result<(Option<usize>, BTreeSet<String>)> {
    let lines: Vec<&str> = body.split('\n').collect();
    let mut fence: Option<(char, usize)> = None;
    let mut in_comment = false;
    let mut last_related: Option<usize> = None;
    let mut existing_dests = BTreeSet::new();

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
        if in_comment {
            if line.contains("-->") {
                in_comment = false;
            }
            continue;
        }
        if let Some(open) = detect_fence_open(line) {
            fence = Some(open);
            continue;
        }
        let trimmed = line.trim_start_matches(' ');
        if trimmed.starts_with("<!--") {
            if !trimmed.contains("-->") {
                in_comment = true;
            }
            continue;
        }
        if is_valid_related_heading(line) {
            last_related = Some(idx);
        } else if last_related.is_some() && is_top_level_heading(line) {
            last_related = None;
        }
        if line.len() - trimmed.len() <= 3 && !line.starts_with('\t') {
            for dest in extract_md_destinations(line) {
                existing_dests.insert(dest);
            }
        }
    }
    if fence.is_some() {
        return Err("target document has an unclosed code fence; close it manually before merging".into());
    }
    Ok((last_related, existing_dests))
}

fn extract_md_destinations(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let bytes = line.as_bytes();
    let mut i = 0;
    while i + 1 < bytes.len() {
        if bytes[i] == b'\\' {
            i += 2;
            continue;
        }
        if bytes[i] == b']' && bytes[i + 1] == b'(' {
            let mut j = i + 2;
            let mut depth = 1usize;
            while j < bytes.len() && depth > 0 {
                if bytes[j] == b'\\' && j + 1 < bytes.len() {
                    j += 2;
                    continue;
                }
                if bytes[j] == b'(' {
                    depth += 1;
                } else if bytes[j] == b')' {
                    depth -= 1;
                }
                j += 1;
            }
            if depth == 0 {
                let raw = line[i + 2..j - 1].trim();
                let dest = raw
                    .strip_prefix('<')
                    .and_then(|s| s.find('>').map(|p| s[..p].trim()))
                    .unwrap_or_else(|| raw.split_whitespace().next().unwrap_or(""));
                if !dest.is_empty() {
                    out.push(dest.to_string());
                }
                i = j;
                continue;
            }
        }
        i += 1;
    }
    out
}

fn insert_append_before_related(body: &str, addition: &str) -> Result<String> {
    let trimmed_add = addition.trim();
    if trimmed_add.is_empty() {
        return Ok(body.to_string());
    }
    let (related_idx, _) = analyze_body_structure(body)?;
    let lines: Vec<&str> = body.split('\n').collect();
    if let Some(rel_idx) = related_idx {
        let before = lines[..rel_idx].join("\n");
        let after = lines[rel_idx..].join("\n");
        let before_t = before.trim_end();
        if before_t.is_empty() {
            Ok(format!("{trimmed_add}\n\n{after}\n"))
        } else {
            Ok(format!("{before_t}\n\n{trimmed_add}\n\n{after}\n"))
        }
    } else {
        let before_t = body.trim_end();
        if before_t.is_empty() {
            Ok(format!("{trimmed_add}\n"))
        } else {
            Ok(format!("{before_t}\n\n{trimmed_add}\n"))
        }
    }
}

fn merge_links_into_body(
    body: &mut String,
    links: &[(String, String)],
    is_zh: bool,
) -> Result<()> {
    let (related_idx, existing_dests) = analyze_body_structure(body)?;
    let missing: Vec<(String, String)> = links
        .iter()
        .filter(|(_, rel)| !existing_dests.contains(rel.as_str()))
        .cloned()
        .collect();
    if missing.is_empty() {
        return Ok(());
    }
    if related_idx.is_some() {
        if !body.ends_with('\n') {
            body.push('\n');
        }
    } else {
        if !body.is_empty() && !body.ends_with('\n') {
            body.push('\n');
        }
        if !body.is_empty() {
            body.push('\n');
        }
        body.push_str(if is_zh { "## 相关笔记\n" } else { "## Related\n" });
    }
    for (id, rel) in missing {
        let label = escape_md_label(&id);
        body.push_str(&format!("- [{label}]({rel})\n"));
    }
    Ok(())
}

fn patch_frontmatter_header(
    raw_lines: &[&str],
    body_start: usize,
    updates: &BTreeMap<&str, String>,
) -> Result<String> {
    if body_start < 2 || raw_lines.first().map(|s| s.trim()) != Some("---") {
        return Err("cannot patch frontmatter: missing opening delimiter".into());
    }
    let close_idx = body_start - 1;
    if raw_lines.get(close_idx).map(|s| s.trim()) != Some("---") {
        return Err("cannot patch frontmatter: missing closing delimiter".into());
    }

    let mut out = vec!["---".to_string()];
    let mut emitted = BTreeSet::new();
    let mut i = 1usize;
    while i < close_idx {
        let line = raw_lines[i];
        let trimmed = line.trim_start();
        let is_top_key = !trimmed.is_empty()
            && !trimmed.starts_with('#')
            && !line.starts_with([' ', '\t']);
        if is_top_key {
            if let Some((k, _)) = line.split_once(':') {
                let key = k.trim();
                if let Some(new_val) = updates.get(key) {
                    out.push(format!("{key}: {new_val}"));
                    emitted.insert(key.to_string());
                    // Skip any indented YAML block-list continuation lines for this key.
                    i += 1;
                    while i < close_idx {
                        let next = raw_lines[i];
                        if next.starts_with([' ', '\t']) || next.trim_start().starts_with("- ") {
                            i += 1;
                        } else {
                            break;
                        }
                    }
                    continue;
                }
            }
        }
        out.push(line.to_string());
        i += 1;
    }
    for (k, v) in updates {
        if !emitted.contains(*k) {
            out.push(format!("{k}: {v}"));
        }
    }
    out.push("---".to_string());
    Ok(out.join("\n"))
}

pub(crate) fn run(args: &Args, cfg: &ResolvedConfig) -> Result<u8> {
    let target_id = args.slug.as_str();
    let vault = Vault::load(&cfg.vault_root, &cfg.vault_config)?;
    let idxs = vault
        .id_index
        .get(target_id)
        .ok_or_else(|| format!("merge target '{target_id}' not found in vault"))?;
    if idxs.len() > 1 {
        return Err(format!("merge target '{target_id}' matches duplicate IDs in vault"));
    }
    let doc = &vault.docs[idxs[0]];
    if doc.frontmatter_error.is_some() {
        return Err(format!(
            "merge target '{target_id}' ({}) has invalid frontmatter",
            doc.rel_path
        ));
    }
    if doc.meta.is_inactive() {
        return Err(format!(
            "merge target '{target_id}' ({}) is inactive ({})",
            doc.rel_path,
            doc.meta.status.as_deref().unwrap_or("inactive")
        ));
    }
    if vault.is_suppressed(target_id) {
        return Err(format!(
            "merge target '{target_id}' ({}) is suppressed by an incorporating or superseding note",
            doc.rel_path
        ));
    }
    if !matches!(
        doc.kind(),
        "core" | "taste" | "capability" | "craft" | "project" | "note" | "draft" | "brief"
    ) {
        return Err(format!(
            "merge target '{target_id}' has unsupported kind '{}' (expected a curated note, not atom)",
            doc.kind()
        ));
    }

    let rel_path = Path::new(&doc.rel_path);
    if !check_safe_existing_file(&cfg.vault_root, rel_path)? {
        return Err(format!("merge target file no longer exists: {}", doc.rel_path));
    }
    let raw = fs::read_to_string(cfg.vault_root.join(rel_path))
        .map_err(|e| format!("failed to read '{}': {e}", doc.rel_path))?;
    let (mut meta, body_start) = parse(&raw, cfg.vault_config.budgets.frontmatter_lines)?;
    let role = crate::vault::detect_role(&doc.rel_path, &cfg.vault_config);
    crate::vault::infer_meta_from_path(&doc.rel_path, role.as_deref(), &cfg.vault_config, &mut meta);
    let raw_lines: Vec<&str> = raw.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l)).collect();
    let old_body = if body_start < raw_lines.len() {
        raw_lines[body_start..].join("\n")
    } else {
        String::new()
    };

    if let Some(s) = args.get("--summary") {
        validate_text_field("--summary", s)?;
        if s.contains(['\n', '\r']) || s.chars().count() > 100 {
            return Err("--summary must be a single-line subject label of 1 to 100 characters".into());
        }
    }

    let add_facets = args.csv("--facets");
    let add_read_when = args.csv("--read-when");
    let add_incorporates = args.csv("--incorporates");
    let add_supersedes = args.csv("--supersedes");
    let explicit_links = args.csv("--link");

    for (flag, items) in [
        ("--facets", &add_facets),
        ("--read-when", &add_read_when),
        ("--incorporates", &add_incorporates),
        ("--supersedes", &add_supersedes),
        ("--link", &explicit_links),
    ] {
        for item in items {
            validate_text_field(flag, item)?;
            if item.contains(['\n', '\r']) {
                return Err(format!("{flag} must use a single line"));
            }
        }
    }

    let append_text = match args.get("--append-file") {
        Some(path) => {
            let expanded = expand_path_vars(path);
            Some(fs::read_to_string(&expanded).map_err(|e| format!("append file '{expanded}': {e}"))?)
        }
        None => args.get("--append").map(str::to_string),
    };
    if let Some(ref txt) = append_text {
        validate_text_field(
            if args.flag("--append-file") { "--append-file" } else { "--append" },
            txt,
        )?;
    }

    let facets = merge_unique(&meta.facets, &add_facets);
    let read_when = merge_unique(&meta.read_when, &add_read_when);
    let incorporates = merge_unique(&meta.incorporates, &add_incorporates);
    let supersedes = merge_unique(&meta.supersedes, &add_supersedes);
    let updated = date(SystemTime::now())?;

    let mut updates: BTreeMap<&str, String> = BTreeMap::new();
    if let Some(s) = args.get("--summary") {
        updates.insert("summary", quote_yaml_scalar(s));
    }
    if !add_facets.is_empty() {
        updates.insert("facets", list(&facets));
    }
    if !add_read_when.is_empty() {
        updates.insert("read_when", list(&read_when));
    }
    if !add_incorporates.is_empty() {
        updates.insert("incorporates", list(&incorporates));
    }
    if !add_supersedes.is_empty() {
        updates.insert("supersedes", list(&supersedes));
    }
    let has_updated_key = meta.raw_keys.iter().any(|k| k == "updated");
    if has_updated_key {
        updates.insert("updated", updated.clone());
    }

    let mut body = old_body.trim_matches('\n').to_string();
    if let Some(ref add) = append_text {
        body = insert_append_before_related(&body, add)?;
    }
    if !explicit_links.is_empty() {
        let links = resolve_related_links(&vault, &doc.rel_path, target_id, &explicit_links, &[])?;
        let is_zh = crate::bind::is_chinese_lang(
            crate::init::extract_global_vault_language(&vault.root_files).as_deref(),
        );
        merge_links_into_body(&mut body, &links, is_zh)?;
    }

    let header = patch_frontmatter_header(&raw_lines, body_start, &updates)?;
    let content = if body.is_empty() {
        format!("{header}\n")
    } else {
        let tail = if body.ends_with('\n') { body } else { format!("{body}\n") };
        format!("{header}\n\n{tail}")
    };
    validate_text_field("merged document output", &content)?;
    let (mut rt, _) = parse(&content, cfg.vault_config.budgets.frontmatter_lines)?;
    crate::vault::infer_meta_from_path(&doc.rel_path, role.as_deref(), &cfg.vault_config, &mut rt);
    if rt.id != meta.id
        || rt.kind != meta.kind
        || rt.created != meta.created
        || rt.status != meta.status
        || rt.doc_type != meta.doc_type
        || rt.scope != meta.scope
        || rt.match_rules != meta.match_rules
        || rt.requires_cap != meta.requires_cap
        || rt.applies != meta.applies
        || rt.constraints != meta.constraints
        || rt.visual_ref != meta.visual_ref
        || rt.source != meta.source
        || rt.tags != meta.tags
        || rt.promoted_to != meta.promoted_to
        || rt.requires_local != meta.requires_local
        || rt.incorporates != incorporates
        || rt.supersedes != supersedes
        || rt.facets != facets
        || rt.read_when != read_when
        || (has_updated_key && rt.updated.as_deref() != Some(updated.as_str()))
    {
        return Err("merged frontmatter round-trip failed".into());
    }
    write_doc(&cfg.vault_root, rel_path, target_id, &content, true, None)?;
    if let Err(e) = crate::index::sync_vault_indexes(cfg) {
        eprintln!(
            "engram: warning: document updated, but index sync failed ({e}); run 'engram index' after fixing markers"
        );
    }
    println!("engram-ref: {target_id}\npath: {}", doc.rel_path);
    Ok(0)
}
