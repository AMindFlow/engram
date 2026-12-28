use crate::capture::{find_secret, has_home_path};
use crate::cli::Args;
use crate::config::ResolvedConfig;
use crate::frontmatter::{
    ALLOWED_AUTHORITIES, ALLOWED_CATEGORIES, ALLOWED_KINDS, ALLOWED_PROJECT_TYPES, ALLOWED_STATUSES,
};
use crate::vault::{inspect_visual_asset, norm_rel, visual_ref, Vault};
use crate::Result;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Default, Clone, Serialize)]
pub struct CheckReport {
    pub checked_files: usize,
    pub managed_files: usize,
    pub ignored_dirs: Vec<String>,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
}

impl CheckReport {
    pub fn passed(&self, strict: bool) -> bool {
        self.errors.is_empty() && (!strict || self.warnings.is_empty())
    }

    pub fn format_text(&self) -> String {
        let mut lines = Vec::new();
        for w in &self.warnings {
            lines.push(format!("WARN: {w}"));
        }
        for e in &self.errors {
            lines.push(format!("ERROR: {e}"));
        }
        lines.push(format!(
            "Checked {} Markdown files ({} managed; skipped dirs: {}): {} error(s), {} warning(s).",
            self.checked_files,
            self.managed_files,
            self.ignored_dirs.join(", "),
            self.errors.len(),
            self.warnings.len()
        ));
        lines.join("\n")
    }
}

pub fn check_obsidian_config(vault_root: &Path) -> Option<Vec<String>> {
    let obs_dir = vault_root.join(".obsidian");
    if !obs_dir.is_dir() {
        return None;
    }
    let mut warnings = Vec::new();
    let app_json = obs_dir.join("app.json");
    if !app_json.is_file() {
        warnings.push(
            ".obsidian/app.json missing: set useMarkdownLinks=true and newLinkFormat=\"relative\""
                .to_string(),
        );
        return Some(warnings);
    }
    match fs::read_to_string(&app_json)
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
    {
        Some(v) => {
            if v.get("useMarkdownLinks").and_then(|x| x.as_bool()) != Some(true) {
                warnings.push(
                    ".obsidian/app.json: recommend \"useMarkdownLinks\": true for portable links"
                        .to_string(),
                );
            }
            if v.get("newLinkFormat").and_then(|x| x.as_str()) != Some("relative") {
                warnings.push(
                    ".obsidian/app.json: recommend \"newLinkFormat\": \"relative\" to avoid shortest-path breakage"
                        .to_string(),
                );
            }
        }
        None => {
            warnings.push(".obsidian/app.json: failed to parse JSON".to_string());
        }
    }
    Some(warnings)
}

pub fn check_vault(cfg: &ResolvedConfig) -> Result<CheckReport> {
    let mut effective_ignores = BTreeSet::new();
    for d in [".git", ".obsidian", ".trash"] {
        effective_ignores.insert(d.to_string());
    }
    for d in &cfg.vault_config.ignore.dirs {
        let n = norm_rel(d);
        if !n.is_empty() {
            effective_ignores.insert(n);
        }
    }
    for r in [
        &cfg.vault_config.roles.captures,
        &cfg.vault_config.roles.archive,
        &cfg.vault_config.roles.assets,
    ] {
        let n = norm_rel(r);
        if !n.is_empty() {
            effective_ignores.insert(n);
        }
    }
    let mut report = CheckReport {
        ignored_dirs: effective_ignores.into_iter().collect(),
        ..Default::default()
    };

    // 1. Validate engram.toml role directories exist (actionable after Obsidian renames).
    for (role, rel) in cfg.vault_config.roles.entries() {
        let cleaned = norm_rel(rel);
        let dir = cfg.vault_root.join(&cleaned);
        if !dir.is_dir() {
            report.errors.push(format!(
                "engram.toml: role '{role}' directory does not exist: '{cleaned}' (if renamed in Obsidian, update [roles].{role} in engram.toml)"
            ));
        }
    }

    // 2. Check .obsidian/app.json link settings.
    if let Some(obs_warnings) = check_obsidian_config(&cfg.vault_root) {
        report.warnings.extend(obs_warnings);
    }

    let vault = Vault::load(&cfg.vault_root, &cfg.vault_config)?;

    // Build wikilink lookup tables (by relative path without .md, and by stem basename).
    let mut by_rel_stem: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    let mut by_basename: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    for p in &vault.all_md_rel_paths {
        let without_ext = p
            .strip_suffix(".md")
            .or_else(|| p.strip_suffix(".MD"))
            .unwrap_or(p);
        by_rel_stem
            .entry(without_ext.to_ascii_lowercase())
            .or_default()
            .push(p.as_str());
        let base = Path::new(without_ext)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(without_ext);
        by_basename
            .entry(base.to_ascii_lowercase())
            .or_default()
            .push(p.as_str());
    }

    // 3. Verify required root bridge docs exist and check their content.
    let present_roots: BTreeSet<&str> = vault
        .root_files
        .iter()
        .map(|rf| rf.rel_path.as_str())
        .collect();
    for required_root in ["AGENTS.md", "CLAUDE.md", "GEMINI.md"] {
        if !present_roots.contains(required_root) {
            report.errors.push(format!(
                "missing required root bridge file '{required_root}'"
            ));
        }
    }
    for rf in &vault.root_files {
        report.checked_files += 1;
        if matches!(rf.rel_path.as_str(), "CLAUDE.md" | "GEMINI.md")
            && rf.lines.join("\n").trim() != "@AGENTS.md"
        {
            report.errors.push(format!(
                "{}: expected '@AGENTS.md' pointer shim",
                rf.rel_path
            ));
        }
        validate_body(
            &cfg.vault_root,
            &rf.abs_path,
            &rf.rel_path,
            &rf.lines,
            0,
            &cfg.vault_config.roles.captures,
            &by_rel_stem,
            &by_basename,
            &mut report,
        );
    }

    // 3b. Validate managed INDEX.md files (no YAML required; exempt from doc_lines budget) and drift.
    let expected_indexes = crate::index::expected_indexes(&vault, &cfg.vault_config);
    let present_indexes: BTreeSet<&str> = vault
        .index_files
        .iter()
        .map(|f| f.rel_path.as_str())
        .collect();
    if !present_indexes.contains("INDEX.md") {
        report.warnings.push(
            "missing root 'INDEX.md' (run 'engram index' to create Obsidian landing page)"
                .to_string(),
        );
    }
    for idx_doc in &vault.index_files {
        report.checked_files += 1;
        validate_body(
            &cfg.vault_root,
            &idx_doc.abs_path,
            &idx_doc.rel_path,
            &idx_doc.lines,
            0,
            &cfg.vault_config.roles.captures,
            &by_rel_stem,
            &by_basename,
            &mut report,
        );
        if idx_doc.rel_path != "INDEX.md" {
            match crate::index::extract_index_block(&idx_doc.lines) {
                Err(e) => report.errors.push(format!("{}: {e}", idx_doc.rel_path)),
                Ok(None) => report.warnings.push(format!(
                    "{}: missing engram index markers (run 'engram index')",
                    idx_doc.rel_path
                )),
                Ok(Some(actual)) => {
                    if let Some(exp) = expected_indexes.get(&idx_doc.rel_path) {
                        if actual.trim_matches('\n') != exp.trim_matches('\n') {
                            report.warnings.push(format!(
                                "{}: INDEX.md is out of sync (run 'engram index')",
                                idx_doc.rel_path
                            ));
                        }
                    }
                }
            }
        }
    }
    for exp_rel in expected_indexes.keys() {
        if !present_indexes.contains(exp_rel.as_str()) {
            report.warnings.push(format!(
                "missing INDEX.md at '{exp_rel}' (run 'engram index')"
            ));
        }
    }

    // 4. Duplicate IDs.
    for (id, idxs) in &vault.id_index {
        if idxs.len() > 1 {
            let paths: Vec<&str> = idxs.iter().map(|&i| vault.docs[i].rel_path.as_str()).collect();
            report.errors.push(format!(
                "duplicate id '{id}' declared in: {}",
                paths.join(", ")
            ));
        }
    }

    // 5. Check every managed doc.
    let canonical_core_rel = format!("{}/CORE.md", norm_rel(&cfg.vault_config.roles.me));
    let mut active_core_paths: Vec<String> = Vec::new();
    for doc in &vault.docs {
        report.checked_files += 1;
        report.managed_files += 1;

        if let Some(ref err) = doc.frontmatter_error {
            report.errors.push(format!("{}: {err}", doc.rel_path));
        } else {
            validate_meta(doc, &vault, &cfg.vault_root, &cfg.vault_config.roles.captures, &mut report);
            if !doc.meta.is_inactive() && doc.meta.kind.as_deref() == Some("core") {
                active_core_paths.push(doc.rel_path.clone());
                if doc.rel_path != canonical_core_rel {
                    report.warnings.push(format!(
                        "{}: core doc should live at '{canonical_core_rel}' so manual fallback finds it deterministically",
                        doc.rel_path
                    ));
                }
            }
            let budget = match doc.meta.kind.as_deref() {
                Some("core") => cfg.vault_config.budgets.core_lines,
                Some("atom") => cfg.vault_config.budgets.atom_lines,
                Some("draft") => 0,
                _ => cfg.vault_config.budgets.doc_lines,
            };
            if budget > 0 && doc.lines.len() > budget {
                let split_hint = match doc.meta.kind.as_deref() {
                    Some("core") => {
                        "; move conditional rules to 10-me/<topic>.md with read_when"
                    }
                    Some("taste" | "capability" | "craft" | "project" | "note") => {
                        "; consider splitting into focused single-topic notes by facet (10-me/<topic>.md, 30-craft/<domain>/<topic>.md, or 40-projects/<slug>/<topic>.md)"
                    }
                    _ => "",
                };
                report.warnings.push(format!(
                    "{}: {} lines exceeds soft budget ({budget}){split_hint}",
                    doc.rel_path,
                    doc.lines.len()
                ));
            }
            if doc.meta.kind.as_deref() == Some("core") {
                let char_count: usize = doc.lines.iter().map(|l| l.chars().count()).sum::<usize>()
                    + doc.lines.len().saturating_sub(1);
                let char_budget = cfg.vault_config.budgets.core_chars;
                if char_budget > 0 && char_count > char_budget {
                    report.warnings.push(format!(
                        "{}: {char_count} chars exceeds core soft budget ({char_budget}); move conditional rules to 10-me/<topic>.md with read_when",
                        doc.rel_path
                    ));
                }
            }
            if !doc.meta.is_inactive() {
                let kind = doc.meta.kind.as_deref().unwrap_or("");
                let (meaningful, has_scaffold_comment) = inspect_body_completeness(&doc.lines, doc.body_start);
                if matches!(kind, "core" | "taste" | "capability" | "craft" | "note") {
                    if meaningful == 0 {
                        report.warnings.push(format!(
                            "{}: hollow curated note (no meaningful body content beyond headings/comments)",
                            doc.rel_path
                        ));
                    } else if has_scaffold_comment {
                        report.warnings.push(format!(
                            "{}: unfilled scaffold comment remains in curated note",
                            doc.rel_path
                        ));
                    }
                } else if kind == "atom"
                    && matches!(doc.meta.category.as_deref(), Some("pitfall" | "decision"))
                    && meaningful == 0
                {
                    report.warnings.push(format!(
                        "{}: pitfall/decision atom has empty body (include context, rationale, and verified fix)",
                        doc.rel_path
                    ));
                }
            }
        }

        validate_body(
            &cfg.vault_root,
            &doc.abs_path,
            &doc.rel_path,
            &doc.lines,
            doc.body_start,
            &cfg.vault_config.roles.captures,
            &by_rel_stem,
            &by_basename,
            &mut report,
        );
    }

    if active_core_paths.len() > 1 {
        report.warnings.push(format!(
            "multiple active core docs found ({}); consolidate into '{canonical_core_rel}'",
            active_core_paths.join(", ")
        ));
    }

    Ok(report)
}

fn validate_meta(
    doc: &crate::vault::VaultDoc,
    vault: &Vault,
    vault_root: &Path,
    captures_role: &str,
    report: &mut CheckReport,
) {
    let m = &doc.meta;
    let rel = &doc.rel_path;

    for uk in &m.unknown_keys {
        report.errors.push(format!("{rel}: unknown frontmatter key '{uk}'"));
    }

    let Some(ref kind) = m.kind else {
        report.errors.push(format!("{rel}:1: missing required frontmatter key 'kind'"));
        return;
    };
    if !ALLOWED_KINDS.contains(&kind.as_str()) {
        report.errors.push(format!(
            "{rel}: invalid kind '{kind}' (expected: {})",
            ALLOWED_KINDS.join(", ")
        ));
        return;
    }

    if let Some(ref st) = m.status {
        if !ALLOWED_STATUSES.contains(&st.as_str()) {
            report.errors.push(format!(
                "{rel}: invalid status '{st}' (expected: {})",
                ALLOWED_STATUSES.join(", ")
            ));
        }
    }

    let require = |present: bool, key: &str, report: &mut CheckReport| {
        if !present {
            report.errors.push(format!("{rel}:1: missing required field '{key}' for kind '{kind}'"));
        }
    };

    match kind.as_str() {
        "core" => {
            require(m.summary.is_some(), "summary", report);
        }
        "note" => {
            require(m.summary.is_some(), "summary", report);
        }
        "taste" | "craft" | "capability" => {
            require(m.summary.is_some(), "summary", report);
        }
        "project" => {
            require(m.id.is_some(), "id", report);
            require(m.summary.is_some(), "summary", report);
            require(m.doc_type.is_some(), "type", report);
            require(m.status.is_some(), "status", report);
            if let Some(ref t) = m.doc_type {
                if !ALLOWED_PROJECT_TYPES.contains(&t.as_str()) {
                    report.errors.push(format!(
                        "{rel}: invalid project type '{t}' (expected: {})",
                        ALLOWED_PROJECT_TYPES.join(", ")
                    ));
                }
            }
        }
        "atom" => {
            require(m.id.is_some(), "id", report);
            require(m.category.is_some(), "category", report);
            require(m.authority.is_some(), "authority", report);
            require(m.scope.is_some(), "scope", report);
            require(m.summary.is_some(), "summary", report);
            require(m.created.is_some(), "created", report);
            if let Some(ref cat) = m.category {
                if !ALLOWED_CATEGORIES.contains(&cat.as_str()) {
                    report.errors.push(format!(
                        "{rel}: invalid category '{cat}' (expected: {})",
                        ALLOWED_CATEGORIES.join(", ")
                    ));
                }
            }
            if let Some(ref auth) = m.authority {
                if !ALLOWED_AUTHORITIES.contains(&auth.as_str()) {
                    report.errors.push(format!(
                        "{rel}: invalid authority '{auth}' (expected: {})",
                        ALLOWED_AUTHORITIES.join(", ")
                    ));
                }
            }
        }
        "draft" | "brief" => {
            require(m.summary.is_some(), "summary", report);
            require(m.created.is_some(), "created", report);
        }
        _ => {}
    }

    if matches!(kind.as_str(), "taste" | "craft" | "capability" | "note")
        && !m.is_inactive()
        && (m.read_when.is_empty() || m.read_when.iter().all(|s| s.trim().is_empty()))
    {
        report.warnings.push(format!(
            "{rel}: missing 'read_when' trigger for routable {kind} doc (add imperative trigger and exclusions)"
        ));
    }

    if let Some(ref sum) = m.summary {
        let sum_len = sum.chars().count();
        if sum_len > 160 {
            report.errors.push(format!(
                "{rel}: 'summary' length {sum_len} exceeds 160 chars"
            ));
        } else if kind != "atom" && sum_len > 100 {
            report.warnings.push(format!(
                "{rel}: 'summary' length {sum_len} exceeds 100 chars (keep summary as a short subject label <=80 chars; put rules in body and triggers in read_when)"
            ));
        }
        if find_secret(sum) {
            report.errors.push(format!("{rel}: detected potential secret in summary"));
        }
    }

    if m.raw_keys.iter().any(|k| k == "doc_language") {
        match m.doc_language.as_deref() {
            None => {
                report.errors.push(format!(
                    "{rel}: 'doc_language' must be a single line of 1 to 64 characters"
                ));
            }
            Some(lang) => {
                let trimmed = lang.trim();
                if trimmed.is_empty() || lang.contains(['\n', '\r']) || trimmed.chars().count() > 64 {
                    report.errors.push(format!(
                        "{rel}: 'doc_language' must be a single line of 1 to 64 characters"
                    ));
                } else if crate::init::is_doc_language_placeholder(trimmed) {
                    report.errors.push(format!(
                        "{rel}: 'doc_language' cannot be placeholder value '{trimmed}'"
                    ));
                } else if find_secret(lang) {
                    report.errors.push(format!("{rel}: detected potential secret in doc_language"));
                } else if has_home_path(lang) {
                    report.warnings.push(format!(
                        "{rel}: hardcoded user path in doc_language reduces portability"
                    ));
                }
            }
        }
    }

    // Active ID resolution for requires_cap and applies.
    // incorporates and supersedes intentionally allow archived/deleted targets.
    for (field, ids) in [("requires_cap", &m.requires_cap), ("applies", &m.applies)] {
        for target_id in ids {
            match vault.id_index.get(target_id) {
                None => report.errors.push(format!(
                    "{rel}: {field} references missing id '{target_id}'"
                )),
                Some(idxs) if idxs.len() > 1 => report.errors.push(format!(
                    "{rel}: {field} references ambiguous duplicate id '{target_id}'"
                )),
                Some(idxs) => {
                    let target = &vault.docs[idxs[0]];
                    if target.meta.is_inactive() {
                        report.errors.push(format!(
                            "{rel}: {field} references inactive id '{target_id}' ({})",
                            target.meta.status.as_deref().unwrap_or("inactive")
                        ));
                    }
                }
            }
        }
    }

    if let Some(ref vr) = m.visual_ref {
        match visual_ref(vault_root, vr, captures_role) {
            Ok(abs) => {
                let info = inspect_visual_asset(&abs);
                if info.is_tiny_placeholder() {
                    if let (Some(w), Some(h)) = (info.width, info.height) {
                        report.warnings.push(format!(
                            "{rel}: visual_ref '{vr}' is a tiny placeholder ({w}x{h} px); not sufficient for visual review"
                        ));
                    }
                }
            }
            Err(err) => {
                report.errors.push(format!("{rel}: {err}"));
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn validate_body(
    vault_root: &Path,
    file_path: &Path,
    rel: &str,
    lines: &[String],
    body_start: usize,
    captures_role: &str,
    by_rel_stem: &BTreeMap<String, Vec<&str>>,
    by_basename: &BTreeMap<String, Vec<&str>>,
    report: &mut CheckReport,
) {
    let mut fence_char: Option<char> = None;
    let mut fence_len = 0usize;
    let captures_norm = norm_rel(captures_role);

    for (idx, line) in lines.iter().enumerate() {
        let line_no = idx + 1;
        if find_secret(line) {
            report.errors.push(format!(
                "{rel}:{line_no}: detected potential secret"
            ));
        }
        if idx < body_start {
            continue;
        }

        if let Some(fc) = fence_char {
            let trimmed = line.trim_start_matches(' ');
            if line.len() - trimmed.len() <= 3 {
                let run = trimmed.chars().take_while(|&c| c == fc).count();
                if run >= fence_len && trimmed[run..].trim().is_empty() {
                    fence_char = None;
                    fence_len = 0;
                }
            }
            continue;
        }

        if let Some((fc, fl)) = detect_fence_open(line) {
            fence_char = Some(fc);
            fence_len = fl;
            continue;
        }

        let cleaned = strip_inline_code(line);

        if has_home_path(&cleaned) {
            report.warnings.push(format!(
                "{rel}:{line_no}: hardcoded user path reduces portability"
            ));
        }

        for wl in extract_wikilinks(&cleaned) {
            report.warnings.push(format!(
                "{rel}:{line_no}: prefer standard relative Markdown link over wikilink [[{wl}]]"
            ));
            let target = wl
                .split('|')
                .next()
                .unwrap_or("")
                .split('#')
                .next()
                .unwrap_or("")
                .trim();
            if target.is_empty() {
                continue;
            }
            let key = norm_rel(target)
                .strip_suffix(".md")
                .unwrap_or(&norm_rel(target))
                .to_ascii_lowercase();
            let hits = if key.contains('/') {
                by_rel_stem.get(&key)
            } else {
                by_rel_stem.get(&key).or_else(|| by_basename.get(&key))
            };
            match hits {
                None => report.errors.push(format!(
                    "{rel}:{line_no}: unresolved wikilink [[{wl}]]"
                )),
                Some(list) if list.len() > 1 => report.errors.push(format!(
                    "{rel}:{line_no}: ambiguous wikilink [[{wl}]] matches: {}",
                    list.join(", ")
                )),
                Some(_) => {}
            }
        }

        for raw_target in extract_md_links(&cleaned) {
            let Some(path_part) = parse_md_link_path(&raw_target) else {
                continue;
            };
            let decoded = percent_decode(&path_part);
            if decoded.is_empty() {
                continue;
            }
            let candidate = if decoded.starts_with('/') {
                normalize_lex(&vault_root.join(decoded.trim_start_matches('/')))
            } else {
                normalize_lex(&file_path.parent().unwrap_or(vault_root).join(&decoded))
            };
            if !candidate.starts_with(vault_root) {
                report.errors.push(format!(
                    "{rel}:{line_no}: relative link escapes vault root: {raw_target}"
                ));
                continue;
            }
            let rel_target = candidate
                .strip_prefix(vault_root)
                .map(|p| p.to_string_lossy().replace('\\', "/"))
                .unwrap_or_default();
            if !captures_norm.is_empty()
                && (rel_target == captures_norm
                    || rel_target
                        .strip_prefix(&captures_norm)
                        .is_some_and(|r| r.starts_with('/')))
            {
                continue;
            }
            if !candidate.exists() {
                report.errors.push(format!(
                    "{rel}:{line_no}: broken relative link: {raw_target}"
                ));
            }
        }
    }
}

fn is_empty_list_marker(trimmed: &str) -> bool {
    if matches!(trimmed, "-" | "*" | "+") {
        return true;
    }
    let digits = trimmed.bytes().take_while(|b| b.is_ascii_digit()).count();
    digits > 0 && matches!(trimmed.as_bytes().get(digits..), Some(b".") | Some(b")"))
}

fn is_scaffold_comment(comment: &str) -> bool {
    const SCAFFOLD_MARKERS: &[&str] = &[
        "Preferred tone, output density",
        "Fast-path vs rigorous gates",
        "Non-negotiable privacy",
        "Measurable criteria",
        "Specific patterns to reject",
        "Good vs bad concrete references",
        "Non-secret workflow notes",
        "Symptom -> Root cause -> Verified fix",
        "Keep host-specific instances",
        "Observable error signal",
        "Ordered elimination steps",
        "Verified underlying cause",
        "Confirmed resolution",
        "Top-screen decisions needed",
        "Problem statement and constraints",
        "Proposed design and trade-offs",
        "Key outcomes and items requiring confirmation",
        "Concise factual summary",
        "Next actions",
        "unfilled scaffold",
        "TODO",
        "TBD",
    ];
    SCAFFOLD_MARKERS.iter().any(|m| comment.contains(m))
}

fn inspect_body_completeness(lines: &[String], body_start: usize) -> (usize, bool) {
    let mut meaningful = 0usize;
    let mut has_scaffold_comment = false;
    let mut fence_char: Option<char> = None;
    let mut fence_len = 0usize;
    let mut in_comment = false;
    let mut in_related_section = false;

    for line in lines.iter().skip(body_start) {
        if in_comment {
            if is_scaffold_comment(line) {
                has_scaffold_comment = true;
            }
            if line.trim_end().ends_with("-->") {
                in_comment = false;
            }
            continue;
        }
        if let Some(fc) = fence_char {
            let trimmed = line.trim_start_matches(' ');
            if line.len() - trimmed.len() <= 3 {
                let run = trimmed.chars().take_while(|&c| c == fc).count();
                if run >= fence_len && trimmed[run..].trim().is_empty() {
                    fence_char = None;
                    fence_len = 0;
                    continue;
                }
            }
            if !in_related_section && !line.trim().is_empty() {
                meaningful += 1;
            }
            continue;
        }
        if let Some((fc, fl)) = detect_fence_open(line) {
            fence_char = Some(fc);
            fence_len = fl;
            continue;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.starts_with("<!--") {
            if is_scaffold_comment(trimmed) {
                has_scaffold_comment = true;
            }
            if !(trimmed.ends_with("-->") && trimmed.len() >= 7) {
                in_comment = true;
            }
            continue;
        }
        if trimmed.starts_with('#')
            && (trimmed.len() == 1
                || trimmed.as_bytes()[1] == b'#'
                || trimmed.as_bytes()[1] == b' ')
        {
            if crate::merge::is_related_heading(trimmed) {
                in_related_section = true;
            } else if trimmed.starts_with("## ") || trimmed.starts_with("# ") {
                in_related_section = false;
            }
            continue;
        }
        if in_related_section || is_empty_list_marker(trimmed) {
            continue;
        }
        meaningful += 1;
    }
    (meaningful, has_scaffold_comment)
}

fn detect_fence_open(line: &str) -> Option<(char, usize)> {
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
    let info = &trimmed[run..];
    if first == '`' && info.contains('`') {
        return None;
    }
    Some((first, run))
}

fn strip_inline_code(line: &str) -> String {
    let chars: Vec<char> = line.chars().collect();
    let mut out = String::with_capacity(line.len());
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '\\' && i + 1 < chars.len() {
            out.push(chars[i]);
            out.push(chars[i + 1]);
            i += 2;
            continue;
        }
        if chars[i] == '`' {
            let mut run_end = i;
            while run_end < chars.len() && chars[run_end] == '`' {
                run_end += 1;
            }
            let tick_len = run_end - i;
            let mut j = run_end;
            let mut matched = None;
            while j < chars.len() {
                if chars[j] == '`' {
                    let mut ce = j;
                    while ce < chars.len() && chars[ce] == '`' {
                        ce += 1;
                    }
                    if ce - j == tick_len {
                        matched = Some(ce);
                        break;
                    }
                    j = ce;
                } else {
                    j += 1;
                }
            }
            if let Some(end) = matched {
                out.push(' ');
                i = end;
                continue;
            }
            for &c in &chars[i..run_end] {
                out.push(c);
            }
            i = run_end;
            continue;
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

fn extract_wikilinks(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = line;
    while let Some(pos) = rest.find("[[") {
        let after = &rest[pos + 2..];
        if let Some(end) = after.find("]]") {
            let inner = &after[..end];
            if !inner.contains('[') && !inner.contains(']') && !inner.is_empty() {
                out.push(inner.to_string());
            }
            rest = &after[end + 2..];
        } else {
            break;
        }
    }
    out
}

fn extract_md_links(line: &str) -> Vec<String> {
    let chars: Vec<char> = line.chars().collect();
    let mut stack = Vec::new();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '\\' && i + 1 < chars.len() {
            i += 2;
            continue;
        }
        if chars[i] == '[' {
            stack.push(i);
            i += 1;
            continue;
        }
        if chars[i] == ']' && stack.pop().is_some() && i + 1 < chars.len() && chars[i + 1] == '(' {
            let mut pos = i + 2;
            let mut depth = 1;
            while pos < chars.len() && depth > 0 {
                if chars[pos] == '\\' && pos + 1 < chars.len() {
                    pos += 2;
                    continue;
                }
                if chars[pos] == '(' {
                    depth += 1;
                } else if chars[pos] == ')' {
                    depth -= 1;
                }
                pos += 1;
            }
            if depth == 0 {
                let target: String = chars[i + 2..pos - 1].iter().collect();
                out.push(target.trim().to_string());
                i = pos;
                continue;
            }
        }
        i += 1;
    }
    out
}

fn parse_md_link_path(raw: &str) -> Option<String> {
    if raw.is_empty() {
        return None;
    }
    let target = if let Some(rest) = raw.strip_prefix('<') {
        let end = rest.find('>')?;
        rest[..end].trim()
    } else {
        raw.split_whitespace().next()?
    };
    if target.is_empty() || target.starts_with('#') || has_uri_scheme(target) {
        return None;
    }
    let path_only = target.split('#').next()?.split('?').next()?;
    if path_only.is_empty() {
        None
    } else {
        Some(path_only.to_string())
    }
}

fn has_uri_scheme(s: &str) -> bool {
    let Some(colon) = s.find(':') else {
        return false;
    };
    if colon < 2 {
        return false;
    }
    let prefix = &s[..colon];
    let mut chars = prefix.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    first.is_ascii_alphabetic()
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-'))
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(h), Some(l)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((h << 4) | l);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn normalize_lex(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

pub(crate) fn run(args: &Args, cfg: &ResolvedConfig) -> Result<u8> {
    let strict = args.flag("--strict");
    let format = args.get("--format").unwrap_or("text");
    let report = match check_vault(cfg) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("engram: {e}");
            return Ok(2);
        }
    };

    if format == "json" {
        let json = serde_json::to_string_pretty(&report)
            .map_err(|e| format!("failed to serialize check report: {e}"))?;
        println!("{json}");
    } else {
        println!("{}", report.format_text());
    }

    Ok(if report.passed(strict) { 0 } else { 1 })
}
