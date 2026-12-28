use crate::{
    capture::{
        encode_md_destination, escape_md_label, list, validate_slug, validate_text,
        validate_text_field, write_doc,
    },
    cli::Args,
    config::{expand_path_vars, ResolvedConfig},
    frontmatter::{parse, quote_yaml_scalar, DocMeta},
    project_match::{inspect, portable},
    vault::{rel_markdown_path, Vault},
    Result,
};
use std::{fs, path::Path};

const BINDINGS_START: &str = "<!-- engram:bindings:start -->";
const BINDINGS_END: &str = "<!-- engram:bindings:end -->";

pub(crate) fn detect_fence_open(line: &str) -> Option<(char, usize)> {
    let trimmed = line.trim_start_matches(' ');
    if line.len() - trimmed.len() > 3 {
        return None;
    }
    let first = trimmed.chars().next()?;
    if first != '`' && first != '~' {
        return None;
    }
    let run = trimmed.chars().take_while(|&c| c == first).count();
    if run < 3 {
        return None;
    }
    if first == '`' && trimmed[run..].contains('`') {
        return None;
    }
    Some((first, run))
}

fn find_standalone_marker_pair(lines: &[&str]) -> Result<Option<(usize, usize)>> {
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
        if trimmed == BINDINGS_START {
            starts.push(idx);
        } else if trimmed == BINDINGS_END {
            ends.push(idx);
        }
    }
    match (starts.len(), ends.len()) {
        (0, 0) => Ok(None),
        (1, 1) if starts[0] < ends[0] => Ok(Some((starts[0], ends[0]))),
        _ => Err(
            "malformed or ambiguous engram bindings markers (expected at most one ordered standalone start/end pair outside code fences); fix manually before running --update"
                .into(),
        ),
    }
}

pub(crate) fn is_chinese_lang(lang: Option<&str>) -> bool {
    let Some(s) = lang else { return false };
    let lower = s.trim().to_ascii_lowercase();
    s.contains("中文")
        || s.contains("汉语")
        || s.contains("漢語")
        || s.contains("华语")
        || s.contains("華語")
        || s.contains("繁体")
        || s.contains("繁體")
        || s.contains("简体")
        || s.contains("簡體")
        || lower == "zh"
        || lower.starts_with("zh-")
        || lower.starts_with("zh_")
        || lower.contains("chinese")
        || lower.contains("mandarin")
}

fn starts_with_heading(text: &str) -> bool {
    let t = text.trim_start();
    t.starts_with("# ") || t.starts_with("## ")
}

fn render_bindings_block(
    vault: &Vault,
    from_rel: &str,
    caps: &[String],
    applies: &[String],
    constraints: &[String],
    is_zh: bool,
) -> Result<String> {
    if caps.is_empty() && applies.is_empty() && constraints.is_empty() {
        return Ok(String::new());
    }
    let mut parts = vec![BINDINGS_START.to_string()];
    if !caps.is_empty() {
        parts.push(if is_zh { "## 本机环境能力" } else { "## Local Capabilities" }.to_string());
        for cap_id in caps {
            if let Some(doc) = vault.find_unique(cap_id).filter(|d| d.active()) {
                validate_text_field(&format!("path of linked doc '{cap_id}'"), &doc.rel_path)?;
                let rel = encode_md_destination(&rel_markdown_path(from_rel, &doc.rel_path));
                let label = escape_md_label(cap_id);
                parts.push(format!("- [{label}]({rel})"));
            } else {
                let bare = cap_id.strip_prefix("cap-").unwrap_or(cap_id);
                parts.push(format!(
                    "- `{cap_id}` _(no 20-env card yet — scaffold with `engram new capability {bare}`)_"
                ));
            }
        }
        parts.push(String::new());
    }
    if !applies.is_empty() {
        parts.push(if is_zh { "## 适用的个人偏好与经验" } else { "## Applied Taste & Craft" }.to_string());
        for app_id in applies {
            if let Some(doc) = vault.find_unique(app_id).filter(|d| d.active()) {
                validate_text_field(&format!("path of linked doc '{app_id}'"), &doc.rel_path)?;
                let rel = encode_md_destination(&rel_markdown_path(from_rel, &doc.rel_path));
                let label = escape_md_label(app_id);
                parts.push(format!("- [{label}]({rel})"));
            } else {
                parts.push(format!("- `{app_id}` _(not found in vault)_"));
            }
        }
        parts.push(String::new());
    }
    if !constraints.is_empty() {
        parts.push(if is_zh { "## 项目约束" } else { "## Constraints" }.to_string());
        for c in constraints {
            parts.push(format!("- {c}"));
        }
        parts.push(String::new());
    }
    parts.push(BINDINGS_END.to_string());
    Ok(parts.join("\n"))
}

fn append_notes_section(body: &mut String, notes: &str, is_zh: bool) {
    let trimmed = notes.trim();
    if trimmed.is_empty() {
        return;
    }
    if starts_with_heading(trimmed) {
        if !body.ends_with('\n') {
            body.push('\n');
        }
        body.push_str(&format!("\n{trimmed}\n"));
        return;
    }
    let notes_heading = if is_zh { "## 备注" } else { "## Notes" };
    if body.contains(&format!("\n{notes_heading}\n"))
        || body.starts_with(&format!("{notes_heading}\n"))
        || body.trim_end().ends_with(notes_heading)
    {
        if !body.ends_with('\n') {
            body.push('\n');
        }
        body.push_str(&format!("\n{trimmed}\n"));
    } else {
        if !body.ends_with('\n') {
            body.push('\n');
        }
        body.push_str(&format!("\n{notes_heading}\n{trimmed}\n"));
    }
}

fn build_hub_body(slug: &str, summary: &str, block: &str, notes: Option<&str>, is_zh: bool) -> String {
    let mut s = format!("\n# {slug}\n\n{summary}\n");
    if !block.is_empty() {
        s.push('\n');
        s.push_str(block);
        s.push('\n');
    }
    if let Some(n) = notes {
        let trimmed = n.trim();
        if !trimmed.is_empty() {
            if starts_with_heading(trimmed) {
                s.push_str(&format!("\n{trimmed}\n"));
            } else {
                let heading = if is_zh { "## 备注" } else { "## Notes" };
                s.push_str(&format!("\n{heading}\n{trimmed}\n"));
            }
        }
    }
    s
}

fn update_body_preserving_prose(
    slug: &str,
    old_summary: Option<&str>,
    summary: &str,
    old_body: &str,
    block: &str,
    notes: Option<&str>,
    is_zh: bool,
) -> Result<String> {
    let default_heading = format!("# {slug}");
    if old_body.trim().is_empty() || old_body.trim() == default_heading {
        return Ok(build_hub_body(slug, summary, block, notes, is_zh));
    }
    let trimmed = old_body.trim_end();
    let lines_owned: Vec<String> = if let Some(prev) = old_summary.filter(|p| *p != summary) {
        let mut heading_seen = false;
        let mut replaced = false;
        trimmed
            .split('\n')
            .map(|line| {
                if !replaced && line.trim() == default_heading {
                    heading_seen = true;
                    line.to_string()
                } else if heading_seen && !replaced && !line.trim().is_empty() {
                    replaced = true;
                    if line.trim() == prev.trim() {
                        summary.to_string()
                    } else {
                        line.to_string()
                    }
                } else {
                    line.to_string()
                }
            })
            .collect()
    } else {
        trimmed.split('\n').map(str::to_string).collect()
    };
    let lines: Vec<&str> = lines_owned.iter().map(String::as_str).collect();
    let mut out = if let Some((start_line, end_line)) = find_standalone_marker_pair(&lines)? {
        let before = lines[..start_line].join("\n");
        let after = lines[end_line + 1..].join("\n");
        let before_t = before.trim_end();
        let after_t = after.trim_start_matches('\n');
        let mut merged = String::new();
        if !before_t.is_empty() {
            merged.push_str(before_t);
            merged.push_str("\n\n");
        }
        if !block.is_empty() {
            merged.push_str(block);
        }
        if !after_t.is_empty() {
            if !merged.is_empty() && !merged.ends_with("\n\n") {
                merged.push_str("\n\n");
            }
            merged.push_str(after_t);
        }
        format!("\n{}\n", merged.trim_matches('\n'))
    } else {
        let rebuilt = lines.join("\n");
        let mut s = format!("\n{}\n", rebuilt.trim_start_matches('\n'));
        if !block.is_empty() {
            s.push_str(&format!("\n{block}\n"));
        }
        s
    };
    if let Some(n) = notes {
        append_notes_section(&mut out, n, is_zh);
    }
    Ok(out)
}

pub(crate) fn merge_unique(existing: &[String], additions: &[String]) -> Vec<String> {
    let mut out = existing.to_vec();
    for item in additions {
        if !out.iter().any(|x| x == item) {
            out.push(item.clone());
        }
    }
    out
}

pub(crate) fn check_safe_existing_file(vault_root: &Path, rel: &Path) -> Result<bool> {
    if rel.is_absolute()
        || rel.components().any(|c| {
            matches!(
                c,
                std::path::Component::ParentDir
                    | std::path::Component::RootDir
                    | std::path::Component::Prefix(_)
            )
        })
    {
        return Err(format!("refusing path outside vault root: {}", rel.display()));
    }
    let canon_root = vault_root.canonicalize().map_err(|e| format!("vault root: {e}"))?;
    let mut current = canon_root.clone();
    if let Some(parent) = rel.parent() {
        for comp in parent.components() {
            current.push(comp);
            match current.symlink_metadata() {
                Ok(meta) if !meta.is_dir() => {
                    return Err(format!("unsafe directory: {}", current.display()));
                }
                Ok(_) => {
                    current = current.canonicalize().map_err(|e| e.to_string())?;
                    if !current.starts_with(&canon_root) {
                        return Err(format!(
                            "unsafe directory escapes vault root: {}",
                            current.display()
                        ));
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
                Err(e) => return Err(e.to_string()),
            }
        }
    }
    let abs = current.join(rel.file_name().ok_or("invalid overlay path")?);
    match abs.symlink_metadata() {
        Ok(meta) if meta.file_type().is_symlink() || !meta.is_file() => Err(format!(
            "refusing unsafe existing overlay (must be regular non-symlink file): {}",
            rel.display()
        )),
        Ok(_) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.to_string()),
    }
}

fn render_preserved_fields(meta: &DocMeta, out: &mut Vec<String>) {
    if !meta.incorporates.is_empty() {
        out.push(format!("incorporates: {}", list(&meta.incorporates)));
    }
    if !meta.supersedes.is_empty() {
        out.push(format!("supersedes: {}", list(&meta.supersedes)));
    }
    if let Some(ref vr) = meta.visual_ref {
        out.push(format!("visual_ref: {}", quote_yaml_scalar(vr)));
    }
    if !meta.facets.is_empty() {
        out.push(format!("facets: {}", list(&meta.facets)));
    }
    if !meta.read_when.is_empty() {
        out.push(format!("read_when: {}", list(&meta.read_when)));
    }
    if !meta.tags.is_empty() {
        out.push(format!("tags: {}", list(&meta.tags)));
    }
    if let Some(ref src) = meta.source {
        out.push(format!("source: {}", quote_yaml_scalar(src)));
    }
    if let Some(ref cr) = meta.created {
        out.push(format!("created: {cr}"));
    }
    if let Some(ref pr) = meta.promoted_to {
        out.push(format!("promoted_to: {}", quote_yaml_scalar(pr)));
    }
}

pub(crate) fn run(args: &Args, config: &ResolvedConfig) -> Result<u8> {
    validate_slug(&args.slug)?;
    let default_id = format!("proj-{}", args.slug);
    let update = args.flag("--update");
    let force = args.flag("--force");
    let rel = Path::new(&config.vault_config.roles.projects)
        .join(&args.slug)
        .join("README.md");

    // Validate parent symlinks and target file type BEFORE reading anything.
    let exists = check_safe_existing_file(&config.vault_root, &rel)?;

    if update && !exists {
        return Err(format!(
            "cannot --update: project overlay does not exist: {}",
            rel.display()
        ));
    }
    if exists && !update && !force {
        return Err(format!(
            "file already exists: {} (pass --update to preserve bindings/body, or --force to replace)",
            rel.display()
        ));
    }

    let rel_str = rel.to_string_lossy().replace('\\', "/");
    let abs = config.vault_root.join(&rel);
    let existing: Option<(DocMeta, String)> = if exists {
        let raw = fs::read_to_string(&abs)
            .map_err(|e| format!("failed to read existing overlay '{}': {e}", rel.display()))?;
        match parse(&raw, config.vault_config.budgets.frontmatter_lines) {
            Ok((mut meta, body_start)) => {
                let role = crate::vault::detect_role(&rel_str, &config.vault_config);
                crate::vault::infer_meta_from_path(&rel_str, role.as_deref(), &config.vault_config, &mut meta);
                let lines: Vec<&str> = raw.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l)).collect();
                let body = if body_start < lines.len() {
                    lines[body_start..].join("\n")
                } else {
                    String::new()
                };
                Some((meta, body))
            }
            Err(e) if update => {
                return Err(format!(
                    "existing overlay '{}' frontmatter invalid (cannot --update; fix or pass --force to replace): {e}",
                    rel.display()
                ));
            }
            Err(e) => {
                eprintln!(
                    "engram: warning: --force is replacing malformed overlay '{}' ({e})",
                    rel.display()
                );
                None
            }
        }
    } else {
        None
    };

    let id = if update {
        existing
            .as_ref()
            .and_then(|(m, _)| m.id.clone())
            .unwrap_or(default_id)
    } else {
        default_id
    };
    let status = if update {
        existing
            .as_ref()
            .and_then(|(m, _)| m.status.as_deref())
            .unwrap_or("active")
    } else {
        "active"
    };
    let existing_type = existing.as_ref().and_then(|(m, _)| m.doc_type.as_deref());
    let kind = args.get("--type").or(existing_type).unwrap_or("repo");
    let doc_language = match args.get("--doc-lang") {
        Some(raw) => Some(crate::init::validate_doc_language("--doc-lang", raw)?),
        None if update => existing
            .as_ref()
            .and_then(|(m, _)| m.doc_language.clone())
            .filter(|dl| !crate::init::is_doc_language_placeholder(dl)),
        None => None,
    };
    let default_summary = format!("Personal overlay and bindings for {} ({kind})", args.slug);
    let summary = args
        .get("--summary")
        .or_else(|| existing.as_ref().and_then(|(m, _)| m.summary.as_deref()))
        .unwrap_or(&default_summary);
    if args.get("--summary").is_some()
        && (summary.contains(['\n', '\r']) || summary.chars().count() > 100)
    {
        return Err("--summary must be a single-line subject label of 1 to 100 characters".into());
    }
    if summary.contains(['\n', '\r']) || summary.chars().count() > 160 {
        return Err("--summary must be a single line of 1 to 160 characters".into());
    }
    let cwd = args.get("--cwd").unwrap_or(".");
    let detect = kind == "repo" || args.flag("--cwd");
    let checkout = inspect(cwd, detect)?;

    let rules = if update && !args.flag("--cwd") && kind == "infra" {
        existing
            .as_ref()
            .map(|(m, _)| m.match_rules.clone())
            .unwrap_or_default()
    } else if !detect {
        Vec::new()
    } else if checkout.remotes.is_empty() {
        vec![portable(&checkout.root)?]
    } else {
        checkout.remotes.into_iter().collect()
    };

    let new_caps = args.csv("--cap");
    let new_applies = args.csv("--apply");
    let new_constraints = args.values("--constraint");
    let notes = match args.get("--body-file") {
        Some(path) => {
            let expanded = expand_path_vars(path);
            Some(fs::read_to_string(&expanded).map_err(|e| format!("body file '{expanded}': {e}"))?)
        }
        None => args.get("--notes").map(str::to_string),
    };
    if let Some(ref n) = notes {
        validate_text_field(if args.flag("--body-file") { "--body-file" } else { "--notes" }, n)?;
    }

    let vault = Vault::load(&config.vault_root, &config.vault_config)?;

    let global_lang = crate::init::extract_global_vault_language(&vault.root_files);
    let is_zh = is_chinese_lang(global_lang.as_deref());
    let (caps, applies, constraints, body) = if update {
        let (old_meta, old_body) = existing.as_ref().unwrap();
        let caps = merge_unique(&old_meta.requires_cap, &new_caps);
        let applies = merge_unique(&old_meta.applies, &new_applies);
        let constraints = merge_unique(&old_meta.constraints, new_constraints);
        let block = render_bindings_block(&vault, &rel_str, &caps, &applies, &constraints, is_zh)?;
        let body = update_body_preserving_prose(
            &args.slug,
            old_meta.summary.as_deref(),
            summary,
            old_body,
            &block,
            notes.as_deref(),
            is_zh,
        )?;
        (caps, applies, constraints, body)
    } else {
        if force {
            if let Some((ref old_meta, ref old_body)) = existing {
                let has_bindings = !old_meta.requires_cap.is_empty()
                    || !old_meta.applies.is_empty()
                    || !old_meta.constraints.is_empty();
                let default_body = format!("# {}", args.slug);
                let has_custom_body = !old_body.trim().is_empty() && old_body.trim() != default_body;
                if has_bindings || has_custom_body {
                    eprintln!(
                        "engram: warning: --force is replacing existing overlay '{}' (existing bindings/body may be overwritten; prefer --update to merge)",
                        rel.display()
                    );
                }
            }
        }
        let block = render_bindings_block(&vault, &rel_str, &new_caps, &new_applies, new_constraints, is_zh)?;
        let body = build_hub_body(&args.slug, summary, &block, notes.as_deref(), is_zh);
        (new_caps, new_applies, new_constraints.to_vec(), body)
    };

    for value in rules
        .iter()
        .chain(&caps)
        .chain(&applies)
        .chain(&constraints)
        .map(String::as_str)
        .chain([summary, &id])
    {
        validate_text(value)?;
        if value.contains(['\n', '\r']) {
            return Err("project fields must use a single line".into());
        }
    }

    let inferred_id = crate::vault::path_inferred_id(&rel_str, &config.vault_config, "project");
    let mut fm = vec![
        "---".to_string(),
        format!("summary: {}", quote_yaml_scalar(summary)),
    ];
    if inferred_id.as_deref() != Some(id.as_str()) {
        fm.push(format!("id: {id}"));
    }
    if kind != "repo" {
        fm.push(format!("type: {kind}"));
    }
    if status != "active" {
        fm.push(format!("status: {status}"));
    }
    if let Some(ref dl) = doc_language {
        fm.push(format!("doc_language: {}", quote_yaml_scalar(dl)));
    }
    if !rules.is_empty() {
        fm.push(format!("match: {}", list(&rules)));
    }
    if !caps.is_empty() {
        fm.push(format!("requires_cap: {}", list(&caps)));
    }
    if !applies.is_empty() {
        fm.push(format!("applies: {}", list(&applies)));
    }
    if !constraints.is_empty() {
        fm.push(format!("constraints: {}", list(&constraints)));
    }
    if update {
        if let Some((ref old_meta, _)) = existing {
            render_preserved_fields(old_meta, &mut fm);
        }
    }
    fm.push("---".to_string());

    let content = format!("{}\n{body}", fm.join("\n"));
    let (mut meta, _) = parse(&content, config.vault_config.budgets.frontmatter_lines)?;
    let role = crate::vault::detect_role(&rel_str, &config.vault_config);
    crate::vault::infer_meta_from_path(&rel_str, role.as_deref(), &config.vault_config, &mut meta);
    if meta.id.as_deref() != Some(&id)
        || meta.kind.as_deref() != Some("project")
        || meta.doc_type.as_deref() != Some(kind)
        || meta.status.as_deref() != Some(status)
        || meta.doc_language != doc_language
        || meta.match_rules != rules
        || meta.requires_cap != caps
        || meta.applies != applies
        || meta.constraints != constraints
        || meta.summary.as_deref() != Some(summary)
    {
        return Err("project frontmatter round-trip failed".into());
    }
    write_doc(
        &config.vault_root,
        &rel,
        &id,
        &content,
        force || update,
        Some(&checkout.root),
    )?;
    if let Err(e) = crate::index::sync_vault_indexes_with_protected(config, Some(&checkout.root)) {
        eprintln!(
            "engram: warning: project overlay written, but index sync failed ({e}); run 'engram index' after fixing markers"
        );
    }
    println!("engram-ref: {id}\npath: {}", rel.display());
    Ok(0)
}
