use crate::cli::Args;
use crate::config::ResolvedConfig;
use crate::doctor::{resolve_capability, CapabilityStatus};
use crate::project_match::{inspect, match_project, ProjectMatch};
use crate::vault::{inspect_visual_asset, norm_rel, visual_ref, Vault, VaultDoc};
use crate::Result;
use serde::Serialize;
use std::collections::BTreeSet;
use std::path::Path;

#[derive(Debug, Clone, Serialize)]
pub struct PreviewItem {
    pub id: Option<String>,
    pub kind: Option<String>,
    pub path: String,
    pub summary: String,
    pub read_when: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct MissingRequired {
    pub code: &'static str,
    pub id: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SuppressedRecord {
    pub id: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ContextReceipt {
    pub vault: String,
    pub host: String,
    pub cwd: String,
    pub facets: Vec<String>,
    pub budget_chars: usize,
    pub used_chars: usize,
    pub matched_project: Option<String>,
    pub global_doc_language: Option<String>,
    pub project_doc_language: Option<String>,
    pub ambiguous_matches: Vec<String>,
    pub constraints: Vec<String>,
    pub loaded_ids: Vec<String>,
    pub suppressed_count: usize,
    pub suppressed_records: Vec<SuppressedRecord>,
    pub capabilities: Vec<CapabilityStatus>,
    pub conflicts: Vec<String>,
    pub omitted_by_budget: Vec<PreviewItem>,
    pub missing_required: Vec<MissingRequired>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ContextSection {
    pub section: String,
    pub id: Option<String>,
    pub kind: Option<String>,
    pub category: Option<String>,
    pub scope: Option<String>,
    pub summary: Option<String>,
    pub facets: Vec<String>,
    pub source: Option<String>,
    pub created: Option<String>,
    pub updated: Option<String>,
    pub path: String,
    pub authority: Option<String>,
    pub visual_ref: Option<String>,
    pub visual_ref_abs: Option<String>,
    pub visual_ref_info: Option<String>,
    pub content: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ContextOutput {
    #[serde(flatten)]
    pub receipt: ContextReceipt,
    pub sections: Vec<ContextSection>,
    pub previews: Vec<PreviewItem>,
}

fn facets_overlap(doc_facets: &[String], active_facets: &[String]) -> bool {
    if active_facets.is_empty() {
        return false;
    }
    doc_facets
        .iter()
        .any(|df| active_facets.iter().any(|af| af.eq_ignore_ascii_case(df)))
}

fn is_cjk_char(ch: char) -> bool {
    matches!(
        ch,
        '\u{3400}'..='\u{4DBF}' | '\u{4E00}'..='\u{9FFF}' | '\u{F900}'..='\u{FAFF}'
    )
}

fn subject_tokens(summary: &str) -> BTreeSet<String> {
    const STOP: &[&str] = &[
        "with", "from", "that", "this", "when", "must", "never", "avoid", "prefer", "always",
        "keep", "make", "into", "over", "only", "than", "then", "also", "using", "used",
        "should", "instead", "before", "after", "check", "checks", "code", "file", "files",
        "note", "rule", "rules", "text", "data", "user", "allow", "enable", "disable", "reject",
        "discard", "remove", "retain", "skip", "omit", "forbid", "drop", "without", "include",
    ];
    let mut out = BTreeSet::new();
    let mut ascii_cur = String::new();
    let mut cjk_cur = Vec::<char>::new();

    let flush_ascii = |tok: &mut String, out: &mut BTreeSet<String>| {
        if tok.is_empty() {
            return;
        }
        let lower = tok.to_ascii_lowercase();
        let is_short_ident = tok.len() >= 2
            && (tok.bytes().any(|b| b.is_ascii_uppercase())
                || tok.bytes().any(|b| b.is_ascii_digit()));
        if (lower.len() >= 4 || is_short_ident) && !STOP.contains(&lower.as_str()) {
            out.insert(lower);
        }
        tok.clear();
    };
    let flush_cjk = |chars: &mut Vec<char>, out: &mut BTreeSet<String>| {
        if chars.is_empty() {
            return;
        }
        let full: String = chars.iter().collect();
        let cleaned = full
            .replace("不允许", "")
            .replace("不使用", "")
            .replace("允许", "")
            .replace("禁止", "")
            .replace("禁用", "")
            .replace("不要", "")
            .replace("避免", "")
            .replace("拒绝", "")
            .replace("启用", "")
            .replace("必须", "")
            .replace("使用", "")
            .replace("保留", "")
            .replace("开启", "")
            .replace("关闭", "");
        let rem: Vec<char> = cleaned.chars().collect();
        if rem.len() == 1 {
            out.insert(rem[0].to_string());
        } else {
            for w in rem.windows(2) {
                out.insert(w.iter().collect());
            }
        }
        chars.clear();
    };

    for ch in summary.chars() {
        if ch.is_ascii_alphanumeric() {
            flush_cjk(&mut cjk_cur, &mut out);
            ascii_cur.push(ch);
        } else if is_cjk_char(ch) {
            flush_ascii(&mut ascii_cur, &mut out);
            cjk_cur.push(ch);
        } else {
            flush_ascii(&mut ascii_cur, &mut out);
            flush_cjk(&mut cjk_cur, &mut out);
        }
    }
    flush_ascii(&mut ascii_cur, &mut out);
    flush_cjk(&mut cjk_cur, &mut out);
    out
}

fn polarity_flags(summary: &str) -> (bool, bool) {
    const NEG: &[&str] = &[
        "never", "avoid", "no", "not", "drop", "ban", "banning", "reject", "disable", "without",
        "forbid", "discard", "remove", "skip", "omit",
    ];
    const POS: &[&str] = &[
        "allow", "use", "enable", "prefer", "require", "keep", "always", "include", "retain",
        "add",
    ];
    const CJK_NEG: &[&str] = &["禁止", "禁用", "不要", "避免", "拒绝", "不允许", "不使用", "关闭"];
    const CJK_POS: &[&str] = &["允许", "启用", "必须", "使用", "保留", "开启", "默认"];

    let mut has_neg = CJK_NEG.iter().any(|p| summary.contains(p));
    let mut has_pos = CJK_POS.iter().any(|p| summary.contains(p));
    let mut cur = String::new();
    let mut flush = |tok: &str| {
        if NEG.contains(&tok) {
            has_neg = true;
        }
        if POS.contains(&tok) {
            has_pos = true;
        }
    };
    for ch in summary.chars() {
        if ch.is_ascii_alphanumeric() {
            cur.push(ch.to_ascii_lowercase());
        } else if !cur.is_empty() {
            flush(&cur);
            cur.clear();
        }
    }
    if !cur.is_empty() {
        flush(&cur);
    }
    (has_neg, has_pos)
}

fn scope_own_tokens(scope: &str) -> BTreeSet<String> {
    let raw = scope
        .strip_prefix("cap:")
        .map(|s| s.strip_prefix("cap-").unwrap_or(s))
        .or_else(|| {
            scope
                .strip_prefix("repo:")
                .map(|s| s.strip_prefix("proj-").unwrap_or(s))
        });
    raw.map(subject_tokens).unwrap_or_default()
}

fn is_likely_conflict(da: &VaultDoc, db: &VaultDoc) -> bool {
    // Always flag explicit authority tension (user-confirmed vs agent-inferred).
    if da.meta.authority != db.meta.authority {
        return true;
    }
    let sa = da.meta.summary.as_deref().unwrap_or("");
    let sb = db.meta.summary.as_deref().unwrap_or("");
    let ta_full = subject_tokens(sa);
    let tb_full = subject_tokens(sb);
    let scope_str = da.meta.scope.as_deref().unwrap_or("");
    let (neg_a, pos_a) = polarity_flags(sa);
    let (neg_b, pos_b) = polarity_flags(sb);
    let opposing = (neg_a && pos_b) || (pos_a && neg_b);
    // Retain full subject overlap (incl. scope words like "docker") for explicit opposing rules.
    if opposing && ta_full.intersection(&tb_full).next().is_some() {
        return true;
    }
    let mut ta = ta_full;
    let mut tb = tb_full;
    let scope_toks = scope_own_tokens(scope_str);
    if !scope_toks.is_empty() {
        ta.retain(|t| !scope_toks.contains(t));
        tb.retain(|t| !scope_toks.contains(t));
    }
    let shared = ta.intersection(&tb).count();
    let union = ta.union(&tb).count();
    let jaccard = if union > 0 {
        shared as f64 / union as f64
    } else {
        0.0
    };

    if scope_str == "global" {
        shared >= 3 || (shared >= 2 && jaccard >= 0.25)
    } else {
        shared >= 2
    }
}

fn doc_is_active(doc: &VaultDoc, vault: &Vault) -> bool {
    if !doc.active() {
        return false;
    }
    if let Some(ref id) = doc.meta.id {
        if vault.is_suppressed(id) {
            return false;
        }
    }
    true
}

fn id_is_unique(vault: &Vault, id: &str) -> bool {
    vault.id_index.get(id).is_some_and(|v| v.len() == 1)
}

fn strip_html_comments(raw: &str) -> String {
    let mut lines_out: Vec<String> = Vec::new();
    let mut in_fence: Option<(char, usize)> = None;
    let mut comment_buf: Option<Vec<String>> = None;

    for line in raw.split('\n') {
        if let Some(ref mut buf) = comment_buf {
            buf.push(line.to_string());
            if line.trim_end().ends_with("-->") {
                comment_buf = None;
            }
            continue;
        }
        let trimmed = line.trim_start_matches(' ');
        let indent = line.len() - trimmed.len();
        if let Some((fc, flen)) = in_fence {
            if indent <= 3 {
                let run = trimmed.chars().take_while(|&c| c == fc).count();
                if run >= flen && trimmed[run..].trim().is_empty() {
                    in_fence = None;
                }
            }
            lines_out.push(line.to_string());
            continue;
        }
        if indent <= 3 {
            if let Some(fc @ ('`' | '~')) = trimmed.chars().next() {
                let run = trimmed.chars().take_while(|&c| c == fc).count();
                if run >= 3 && !(fc == '`' && trimmed[run..].contains('`')) {
                    in_fence = Some((fc, run));
                    lines_out.push(line.to_string());
                    continue;
                }
            }
        }
        // Only strip standalone HTML comment lines/blocks (never inline prose or code spans).
        if trimmed.starts_with("<!--") {
            if trimmed.trim_end().ends_with("-->") && trimmed.trim_end().len() >= 7 {
                continue;
            }
            comment_buf = Some(vec![line.to_string()]);
            continue;
        }
        lines_out.push(line.to_string());
    }
    // Fail-safe: restore unclosed comment block verbatim instead of dropping content.
    if let Some(unclosed) = comment_buf {
        lines_out.extend(unclosed);
    }

    // Collapse consecutive blank lines ONLY outside fenced code blocks.
    let mut out = String::with_capacity(raw.len());
    let mut fence: Option<(char, usize)> = None;
    let mut blanks = 0usize;
    for line in &lines_out {
        let trimmed = line.trim_start_matches(' ');
        let indent = line.len() - trimmed.len();
        if let Some((fc, flen)) = fence {
            if indent <= 3 {
                let run = trimmed.chars().take_while(|&c| c == fc).count();
                if run >= flen && trimmed[run..].trim().is_empty() {
                    fence = None;
                }
            }
            blanks = 0;
            out.push_str(line);
            out.push('\n');
            continue;
        }
        if indent <= 3 {
            if let Some(fc @ ('`' | '~')) = trimmed.chars().next() {
                let run = trimmed.chars().take_while(|&c| c == fc).count();
                if run >= 3 && !(fc == '`' && trimmed[run..].contains('`')) {
                    fence = Some((fc, run));
                    blanks = 0;
                    out.push_str(line);
                    out.push('\n');
                    continue;
                }
            }
        }
        if line.trim().is_empty() {
            blanks += 1;
            if blanks <= 1 {
                out.push('\n');
            }
        } else {
            blanks = 0;
            out.push_str(line);
            out.push('\n');
        }
    }
    out.trim_matches(['\n', '\r']).to_string()
}

pub(crate) fn run(args: &Args, cfg: &ResolvedConfig) -> Result<u8> {
    let vault = match Vault::load(&cfg.vault_root, &cfg.vault_config) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("engram: {e}");
            return Ok(2);
        }
    };
    let cwd_raw = args.get("--cwd").unwrap_or(".");
    let checkout = inspect(cwd_raw, args.get("--project").is_none())?;
    let cwd_canon = checkout.cwd.clone();
    let active_facets: Vec<String> = args
        .csv("--facets")
        .into_iter()
        .map(|s| s.to_ascii_lowercase())
        .collect();
    let budget = args
        .get("--budget")
        .map(|s| s.parse::<usize>().unwrap_or(cfg.vault_config.budgets.default_context_chars))
        .unwrap_or(cfg.vault_config.budgets.default_context_chars);
    let required_ids = args.csv("--require");
    let do_probe = args.flag("--probe");
    let strict_caps = args.flag("--strict-caps");
    let format = args.get("--format").unwrap_or("md");

    let used_chars = 0usize;
    let omitted_chars = 0usize;
    let loaded_doc_indices: BTreeSet<usize> = BTreeSet::new();
    let omitted_doc_indices: BTreeSet<usize> = BTreeSet::new();
    let loaded_ids: Vec<String> = Vec::new();
    let loaded_id_set: BTreeSet<String> = BTreeSet::new();
    let incorporated_by_loaded: BTreeSet<String> = BTreeSet::new();
    let omitted_by_budget: Vec<PreviewItem> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();
    let sections: Vec<ContextSection> = Vec::new();

    for (role, rel) in cfg.vault_config.roles.entries() {
        let cleaned = norm_rel(rel);
        if !cfg.vault_root.join(&cleaned).is_dir() {
            warnings.push(format!(
                "engram.toml: role '{role}' directory does not exist: '{cleaned}' (if renamed in Obsidian, update [roles].{role} in engram.toml)"
            ));
        }
    }

    for (dup_id, idxs) in &vault.id_index {
        if idxs.len() > 1 {
            warnings.push(format!(
                "duplicate id '{dup_id}' across {} docs (run `engram check`); refusing to treat as unique",
                idxs.len()
            ));
        }
    }

    struct DocAccum {
        used_chars: usize,
        omitted_chars: usize,
        loaded_doc_indices: BTreeSet<usize>,
        omitted_doc_indices: BTreeSet<usize>,
        loaded_ids: Vec<String>,
        loaded_id_set: BTreeSet<String>,
        incorporated_by_loaded: BTreeSet<String>,
        omitted_by_budget: Vec<PreviewItem>,
        sections: Vec<ContextSection>,
    }
    impl DocAccum {
        #[allow(clippy::too_many_arguments)]
        fn add(
            &mut self,
            vault: &Vault,
            cfg: &ResolvedConfig,
            budget: usize,
            section: &str,
            idx: usize,
            doc: &VaultDoc,
            check_visual: bool,
            warns: &mut Vec<String>,
        ) -> bool {
            if self.loaded_doc_indices.contains(&idx) {
                return true;
            }
            let body = strip_html_comments(&doc.body());
            let meta_cost = doc.meta.summary.as_deref().map_or(0, |s| s.chars().count())
                + doc.meta.category.as_deref().map_or(0, |s| s.chars().count())
                + doc.meta.scope.as_deref().map_or(0, |s| s.chars().count())
                + doc.meta.source.as_deref().map_or(0, |s| s.chars().count())
                + doc.meta.created.as_deref().map_or(0, |s| s.chars().count())
                + doc.meta.updated.as_deref().map_or(0, |s| s.chars().count())
                + doc.meta.facets.iter().map(|s| s.chars().count() + 1).sum::<usize>();
            let cost = meta_cost + body.chars().count();
            if self.used_chars + cost > budget {
                if self.omitted_doc_indices.insert(idx) {
                    self.omitted_chars = self.omitted_chars.saturating_add(cost);
                    self.omitted_by_budget.push(PreviewItem {
                        id: doc.meta.id.clone(),
                        kind: doc.meta.kind.clone(),
                        path: doc.rel_path.clone(),
                        summary: doc.meta.summary.clone().unwrap_or_default(),
                        read_when: doc.meta.read_when.clone(),
                    });
                }
                return false;
            }
            self.used_chars += cost;
            self.loaded_doc_indices.insert(idx);
            if let Some(ref id) = doc.meta.id {
                if id_is_unique(vault, id) && self.loaded_id_set.insert(id.clone()) {
                    self.loaded_ids.push(id.clone());
                    for inc in &doc.meta.incorporates {
                        self.incorporated_by_loaded.insert(inc.clone());
                    }
                }
            }
            let mut vr_out = None;
            let mut vr_abs = None;
            let mut vr_info = None;
            if check_visual {
                if let Some(ref vr) = doc.meta.visual_ref {
                    match visual_ref(&cfg.vault_root, vr, &cfg.vault_config.roles.captures) {
                        Ok(abs) => {
                            let info = inspect_visual_asset(&abs);
                            if info.is_tiny_placeholder() {
                                if let (Some(w), Some(h)) = (info.width, info.height) {
                                    warns.push(format!(
                                        "visual_ref '{vr}' is a tiny placeholder ({w}x{h} px); not sufficient for visual review"
                                    ));
                                }
                            }
                            vr_info = Some(info.summary());
                            vr_abs = Some(abs.display().to_string());
                            vr_out = Some(vr.clone());
                        }
                        Err(e) => {
                            warns.push(format!("{} visual_ref invalid: {e}", doc.rel_path));
                            vr_out = Some(format!("{vr} (MISSING)"));
                        }
                    }
                }
            }
            self.sections.push(ContextSection {
                section: section.to_string(),
                id: doc.meta.id.clone(),
                kind: doc.meta.kind.clone(),
                category: doc.meta.category.clone(),
                scope: doc.meta.scope.clone(),
                summary: doc.meta.summary.clone(),
                facets: doc.meta.facets.clone(),
                source: doc.meta.source.clone(),
                created: doc.meta.created.clone(),
                updated: doc.meta.updated.clone(),
                path: doc.rel_path.clone(),
                authority: doc.meta.authority.clone(),
                visual_ref: vr_out,
                visual_ref_abs: vr_abs,
                visual_ref_info: vr_info,
                content: body,
            });
            true
        }
    }
    let mut acc = DocAccum {
        used_chars,
        omitted_chars,
        loaded_doc_indices,
        omitted_doc_indices,
        loaded_ids,
        loaded_id_set,
        incorporated_by_loaded,
        omitted_by_budget,
        sections,
    };

    // 1. Project match & constraints (constraints are NEVER dropped by budget).
    let (matched_idx, ambiguous_matches) = if let Some(proj_arg) = args.get("--project") {
        let proj_target = proj_arg.trim();
        let proj_prefixed = format!("proj-{proj_target}");
        let hits: Vec<usize> = vault
            .docs
            .iter()
            .enumerate()
            .filter(|(_, d)| {
                doc_is_active(d, &vault)
                    && d.kind() == "project"
                    && d.meta
                        .id
                        .as_deref()
                        .is_some_and(|id| id == proj_target || id == proj_prefixed)
            })
            .map(|(i, _)| i)
            .collect();
        match hits.as_slice() {
            [] => {
                eprintln!("engram: project '{proj_target}' not found or inactive");
                return Ok(2);
            }
            [idx] => (Some(*idx), Vec::new()),
            _ => {
                eprintln!("engram: ambiguous --project '{proj_target}'");
                return Ok(2);
            }
        }
    } else {
        match match_project(&vault, &checkout) {
            ProjectMatch::None => (None, Vec::new()),
            ProjectMatch::Matched(i) => {
                if doc_is_active(&vault.docs[i], &vault) {
                    (Some(i), Vec::new())
                } else {
                    (None, Vec::new())
                }
            }
            ProjectMatch::Ambiguous(idxs) => {
                let names: Vec<String> = idxs
                    .iter()
                    .map(|&i| {
                        let d = &vault.docs[i];
                        d.meta.id.clone().unwrap_or_else(|| d.rel_path.clone())
                    })
                    .collect();
                warnings.push(format!(
                    "ambiguous project match for '{}': {} (refusing to guess)",
                    cwd_canon.display(),
                    names.join(", ")
                ));
                (None, names)
            }
        }
    };

    let matched_project_id = matched_idx
        .and_then(|i| vault.docs[i].meta.id.clone())
        .filter(|id| id_is_unique(&vault, id));
    let global_doc_language = crate::init::extract_global_vault_language(&vault.root_files);
    let project_doc_language = matched_idx
        .and_then(|i| vault.docs[i].meta.doc_language.clone())
        .filter(|dl| {
            !crate::init::is_doc_language_placeholder(dl)
                && !crate::capture::find_secret(dl)
                && !crate::config::contains_sensitive_env(dl)
        });
    if global_doc_language.is_none() {
        warnings.push(
            "global vault document language is not yet confirmed in AGENTS.md (## Document Language); confirm with the user and record it in AGENTS.md before writing global vault notes"
                .to_string(),
        );
    }
    if let Some(ref pid) = matched_project_id {
        if project_doc_language.is_none() {
            let slug = pid.strip_prefix("proj-").unwrap_or(pid);
            warnings.push(format!(
                "matched project '{pid}' has no confirmed doc_language yet; confirm with the user and record it via 'engram bind {slug} --update --doc-lang <language>'"
            ));
        }
    }
    let constraints = matched_idx
        .map(|i| vault.docs[i].meta.constraints.clone())
        .unwrap_or_default();

    // 2. Active kind: core docs.
    for (idx, doc) in vault.docs.iter().enumerate() {
        if doc.meta.kind.as_deref() == Some("core") && doc_is_active(doc, &vault) {
            acc.add(&vault, cfg, budget, "core", idx, doc, false, &mut warnings);
        }
    }

    // 3. Matched project doc + same-directory facet-matched siblings.
    let mut bound_caps: Vec<String> = Vec::new();
    let mut bound_applies: Vec<String> = Vec::new();
    if let Some(pidx) = matched_idx {
        let pdoc = &vault.docs[pidx];
        bound_caps = pdoc.meta.requires_cap.clone();
        bound_applies = pdoc.meta.applies.clone();
        acc.add(&vault, cfg, budget, "project", pidx, pdoc, true, &mut warnings);

        let parent = Path::new(&pdoc.rel_path)
            .parent()
            .map(|p| norm_rel(&p.to_string_lossy()))
            .filter(|s| !s.is_empty());
        if let Some(ref pdir) = parent {
            let prefix = format!("{pdir}/");
            for (idx, doc) in vault.docs.iter().enumerate() {
                if idx == pidx || !doc.rel_path.starts_with(&prefix) {
                    continue;
                }
                if !doc_is_active(doc, &vault) {
                    continue;
                }
                if matches!(
                    doc.meta.kind.as_deref(),
                    Some("atom" | "draft" | "brief" | "project")
                ) {
                    continue;
                }
                let include = if doc.meta.kind.as_deref() == Some("note") {
                    facets_overlap(&doc.meta.facets, &active_facets)
                } else {
                    active_facets.is_empty()
                        || doc.meta.facets.is_empty()
                        || facets_overlap(&doc.meta.facets, &active_facets)
                };
                if include {
                    acc.add(&vault, cfg, budget, "project", idx, doc, true, &mut warnings);
                }
            }
        }
    }

    // 4. Bound requires_cap capability docs + Local Capability Resolver.
    let mut capabilities = Vec::new();
    let mut seen_caps = BTreeSet::new();
    for cap_id in &bound_caps {
        if !seen_caps.insert(cap_id.clone()) {
            continue;
        }
        let cap_idx = vault
            .id_index
            .get(cap_id)
            .filter(|v| v.len() == 1)
            .map(|v| v[0]);
        let cap_doc = cap_idx
            .map(|i| &vault.docs[i])
            .filter(|d| doc_is_active(d, &vault) && d.kind() == "capability");
        if let Some(d) = cap_doc {
            acc.add(&vault, cfg, budget, "capability", cap_idx.unwrap(), d, true, &mut warnings);
        } else if cap_idx.is_some() {
            warnings.push(format!("bound capability '{cap_id}' doc is inactive, suppressed, or not kind: capability"));
        } else {
            warnings.push(format!("bound capability '{cap_id}' has no unique capability doc in vault"));
        }
        capabilities.push(resolve_capability(
            cap_id,
            cap_doc.is_some_and(|d| d.meta.requires_local),
            cap_doc.is_some(),
            cap_doc.map(|d| d.rel_path.clone()),
            cap_doc.and_then(|d| d.meta.summary.clone()),
            cfg.capabilities.get(cap_id),
            do_probe,
        ));
    }

    // 5. Bound applies taste/craft docs.
    for apply_id in &bound_applies {
        if let Some(idxs) = vault.id_index.get(apply_id) {
            if idxs.len() == 1 {
                let doc = &vault.docs[idxs[0]];
                if doc_is_active(doc, &vault) {
                    acc.add(&vault, cfg, budget, "applied", idxs[0], doc, true, &mut warnings);
                } else {
                    warnings.push(format!("bound guidance '{apply_id}' is inactive or suppressed"));
                }
            } else {
                warnings.push(format!("bound guidance '{apply_id}' matches duplicate IDs"));
            }
        } else {
            warnings.push(format!("bound guidance '{apply_id}' not found in vault"));
        }
    }

    // 5.5 Auto-load facet-matched personal/global `kind: taste` docs so distilled taste rules apply cross-project.
    let projects_prefix = norm_rel(&cfg.vault_config.roles.projects);
    let is_global_evergreen = |doc: &VaultDoc| -> bool {
        let in_projects = !projects_prefix.is_empty()
            && (doc.rel_path == projects_prefix
                || doc
                    .rel_path
                    .strip_prefix(&projects_prefix)
                    .is_some_and(|r| r.starts_with('/')));
        !in_projects && doc.meta.scope.as_deref().is_none_or(|s| s == "global")
    };
    let matched_parent = matched_idx.and_then(|i| Path::new(&vault.docs[i].rel_path).parent());
    if !active_facets.is_empty() {
        let taste_idxs: Vec<usize> = vault
            .docs
            .iter()
            .enumerate()
            .filter(|(_, doc)| {
                doc.meta.kind.as_deref() == Some("taste")
                    && doc_is_active(doc, &vault)
                    && is_global_evergreen(doc)
                    && facets_overlap(&doc.meta.facets, &active_facets)
            })
            .map(|(i, _)| i)
            .collect();
        for idx in taste_idxs {
            acc.add(&vault, cfg, budget, "taste", idx, &vault.docs[idx], true, &mut warnings);
        }
    }

    // 6. Active non-suppressed atoms matching scope + facets.
    let mut candidate_atoms: Vec<usize> = Vec::new();
    let mut suppressed_records: Vec<SuppressedRecord> = Vec::new();
    let mut missing_cap_docs: BTreeSet<String> = BTreeSet::new();
    let mut deferred_incorporated: Vec<(usize, String, Vec<String>)> = Vec::new();
    let mut owner_docs_to_load: Vec<usize> = Vec::new();
    let mut seen_owner_docs: BTreeSet<usize> = BTreeSet::new();
    for (idx, doc) in vault.docs.iter().enumerate() {
        if doc.meta.kind.as_deref() != Some("atom") || doc.frontmatter_error.is_some() {
            continue;
        }
        let Some(ref scope) = doc.meta.scope else {
            continue;
        };
        let is_repo_match = matched_project_id
            .as_deref()
            .is_some_and(|pid| scope == &format!("repo:{pid}"));
        let is_cap_match = bound_caps
            .iter()
            .any(|cid| scope == &format!("cap:{cid}"));
        let is_local_cap_match = matched_project_id.is_none()
            && cfg
                .capabilities
                .keys()
                .any(|cid| scope == &format!("cap:{cid}"));
        let is_global = scope == "global";
        if !(is_repo_match || is_cap_match || is_local_cap_match || is_global) {
            continue;
        }
        let facet_match = if active_facets.is_empty() {
            true
        } else if is_repo_match || is_cap_match || is_local_cap_match {
            doc.meta.facets.is_empty() || facets_overlap(&doc.meta.facets, &active_facets)
        } else {
            facets_overlap(&doc.meta.facets, &active_facets)
        };
        if !facet_match {
            continue;
        }
        if let Some(id) = doc.meta.id.as_deref() {
            if doc.meta.is_inactive() {
                suppressed_records.push(SuppressedRecord {
                    id: id.to_string(),
                    reason: format!("inactive: {}", doc.meta.status.as_deref().unwrap_or("inactive")),
                });
                continue;
            }
            if let Some(owners) = vault.superseded_by.get(id) {
                suppressed_records.push(SuppressedRecord {
                    id: id.to_string(),
                    reason: format!("superseded_by: {}", owners.join(", ")),
                });
                continue;
            }
            if let Some(owners) = vault.incorporated_by.get(id) {
                for owner_id in owners {
                    if let Some(owner_idx) = vault
                        .id_index
                        .get(owner_id)
                        .filter(|v| v.len() == 1)
                        .map(|v| v[0])
                    {
                        let owner_doc = &vault.docs[owner_idx];
                        let same_matched_dir = matched_parent
                            .is_some_and(|p| Path::new(&owner_doc.rel_path).parent() == Some(p));
                        let allowed_owner = doc_is_active(owner_doc, &vault)
                            && ((matches!(
                                owner_doc.meta.kind.as_deref(),
                                Some("core" | "taste" | "craft" | "capability")
                            ) && (is_global_evergreen(owner_doc) || same_matched_dir))
                                || (owner_doc.meta.kind.as_deref() == Some("project")
                                    && matched_idx == Some(owner_idx)));
                        if allowed_owner && seen_owner_docs.insert(owner_idx) {
                            owner_docs_to_load.push(owner_idx);
                        }
                    }
                }
                deferred_incorporated.push((idx, id.to_string(), owners.clone()));
                continue;
            }
        } else if doc.meta.is_inactive() {
            suppressed_records.push(SuppressedRecord {
                id: doc.rel_path.clone(),
                reason: format!("inactive: {}", doc.meta.status.as_deref().unwrap_or("inactive")),
            });
            continue;
        }
        if let Some(cap_id) = scope.strip_prefix("cap:") {
            let has_doc = vault.find_unique(cap_id).is_some_and(|d| {
                d.active()
                    && d.kind() == "capability"
                    && !d.meta.id.as_deref().is_some_and(|id| vault.is_suppressed(id))
            });
            if !has_doc {
                missing_cap_docs.insert(cap_id.to_string());
            }
        }
        candidate_atoms.push(idx);
    }

    // Attempt to load eligible incorporating docs BEFORE deciding atom suppression.
    for owner_idx in owner_docs_to_load {
        acc.add(&vault, cfg, budget, "incorporated", owner_idx, &vault.docs[owner_idx], true, &mut warnings);
    }
    let mut keep_raw_atoms: Vec<usize> = Vec::new();
    for (idx, id, owners) in deferred_incorporated {
        let covered = owners.iter().any(|owner_id| {
            acc.loaded_id_set.contains(owner_id)
                || vault
                    .id_index
                    .get(owner_id)
                    .filter(|v| v.len() == 1)
                    .is_some_and(|v| acc.omitted_doc_indices.contains(&v[0]))
        });
        if covered {
            suppressed_records.push(SuppressedRecord {
                id,
                reason: format!("incorporated_by: {}", owners.join(", ")),
            });
        } else {
            warnings.push(format!(
                "atom '{id}' is incorporated by unloaded out-of-scope doc(s) [{}]; keeping raw atom in context to avoid memory loss",
                owners.join(", ")
            ));
            keep_raw_atoms.push(idx);
        }
    }
    for idx in keep_raw_atoms {
        if let Some(cap_id) = vault.docs[idx].meta.scope.as_deref().and_then(|s| s.strip_prefix("cap:")) {
            let has_doc = vault.find_unique(cap_id).is_some_and(|d| {
                d.active()
                    && d.kind() == "capability"
                    && !d.meta.id.as_deref().is_some_and(|id| vault.is_suppressed(id))
            });
            if !has_doc {
                missing_cap_docs.insert(cap_id.to_string());
            }
        }
        candidate_atoms.push(idx);
    }
    for cap_id in missing_cap_docs {
        warnings.push(format!(
            "capability '{cap_id}' referenced by active atom(s) has no 20-env card yet"
        ));
    }
    let suppressed_count = suppressed_records.len();

    candidate_atoms.sort_by(|&a, &b| {
        let da = &vault.docs[a];
        let db = &vault.docs[b];
        let rank = |d: &VaultDoc| match d.meta.authority.as_deref() {
            Some("user-confirmed") => 0u8,
            _ => 1u8,
        };
        rank(da)
            .cmp(&rank(db))
            .then_with(|| db.meta.created.cmp(&da.meta.created))
            .then_with(|| da.meta.id.cmp(&db.meta.id))
    });

    for &idx in &candidate_atoms {
        acc.add(&vault, cfg, budget, "atom", idx, &vault.docs[idx], true, &mut warnings);
    }
    let DocAccum {
        used_chars,
        omitted_chars,
        loaded_doc_indices,
        omitted_doc_indices,
        loaded_ids,
        loaded_id_set,
        incorporated_by_loaded,
        omitted_by_budget,
        sections,
    } = acc;

    // Conflict detection over ALL matched candidate atoms (bounded to avoid O(n^2) blowup).
    const MAX_CONFLICTS: usize = 25;
    let mut conflicts = Vec::new();
    let mut extra_conflicts = 0usize;
    for i in 0..candidate_atoms.len() {
        for j in (i + 1)..candidate_atoms.len() {
            let idx_a = candidate_atoms[i];
            let idx_b = candidate_atoms[j];
            let da = &vault.docs[idx_a];
            let db = &vault.docs[idx_b];
            if da.meta.scope == db.meta.scope && da.meta.category == db.meta.category {
                let overlap = (da.meta.facets.is_empty() && db.meta.facets.is_empty())
                    || da
                        .meta
                        .facets
                        .iter()
                        .any(|fa| db.meta.facets.iter().any(|fb| fa.eq_ignore_ascii_case(fb)));
                if overlap && is_likely_conflict(da, db) {
                    if conflicts.len() < MAX_CONFLICTS {
                        let ida = da.meta.id.as_deref().unwrap_or(&da.rel_path);
                        let idb = db.meta.id.as_deref().unwrap_or(&db.rel_path);
                        let tag_a = if omitted_doc_indices.contains(&idx_a) { " (omitted by budget)" } else { "" };
                        let tag_b = if omitted_doc_indices.contains(&idx_b) { " (omitted by budget)" } else { "" };
                        conflicts.push(format!(
                            "potential conflict ({} / {}): {} [{}]{tag_a} vs {} [{}]{tag_b}",
                            da.meta.scope.as_deref().unwrap_or(""),
                            da.meta.category.as_deref().unwrap_or(""),
                            ida,
                            da.meta.authority.as_deref().unwrap_or(""),
                            idb,
                            db.meta.authority.as_deref().unwrap_or("")
                        ));
                    } else {
                        extra_conflicts += 1;
                    }
                }
            }
        }
    }
    if extra_conflicts > 0 {
        conflicts.push(format!("... and {extra_conflicts} additional potential conflict(s) (truncated at {MAX_CONFLICTS})"));
    }

    // 7. Preview-only list for other facet-matched taste/capability/craft docs.
    // Skip docs already loaded OR already listed in omitted_by_budget.
    let mut previews = Vec::new();
    if !active_facets.is_empty() {
        for (idx, doc) in vault.docs.iter().enumerate() {
            if loaded_doc_indices.contains(&idx)
                || omitted_doc_indices.contains(&idx)
                || !doc_is_active(doc, &vault)
            {
                continue;
            }
            if !matches!(
                doc.meta.kind.as_deref(),
                Some("taste" | "capability" | "craft")
            ) {
                continue;
            }
            if facets_overlap(&doc.meta.facets, &active_facets) {
                previews.push(PreviewItem {
                    id: doc.meta.id.clone(),
                    kind: doc.meta.kind.clone(),
                    path: doc.rel_path.clone(),
                    summary: doc.meta.summary.clone().unwrap_or_default(),
                    read_when: doc.meta.read_when.clone(),
                });
            }
        }
    }

    // Verify --require IDs (duplicate IDs NEVER satisfy --require).
    let mut missing_required = Vec::new();
    let mut seen_req = BTreeSet::new();
    for req_id in &required_ids {
        if !seen_req.insert(req_id.clone()) {
            continue;
        }
        if vault.id_index.get(req_id).is_some_and(|v| v.len() > 1) {
            missing_required.push(MissingRequired {
                code: "MISSING_REQUIRED_RECORD",
                id: req_id.clone(),
                reason: "ambiguous_duplicate_id".to_string(),
            });
            continue;
        }
        if loaded_id_set.contains(req_id) || incorporated_by_loaded.contains(req_id) {
            continue;
        }
        let reason = if let Some(owners) = vault.incorporated_by.get(req_id) {
            format!("incorporated_by_unloaded: {}", owners.join(", "))
        } else if let Some(owners) = vault.superseded_by.get(req_id) {
            format!("superseded_by: {}", owners.join(", "))
        } else if omitted_by_budget
            .iter()
            .any(|item| item.id.as_deref() == Some(req_id.as_str()))
        {
            "omitted_by_budget".to_string()
        } else if let Some(idxs) = vault.id_index.get(req_id) {
            let doc = &vault.docs[idxs[0]];
            if doc.meta.is_inactive() {
                format!(
                    "inactive_status: {}",
                    doc.meta.status.as_deref().unwrap_or("inactive")
                )
            } else {
                "out_of_scope_or_facet".to_string()
            }
        } else {
            "not_found_in_vault".to_string()
        };
        missing_required.push(MissingRequired {
            code: "MISSING_REQUIRED_RECORD",
            id: req_id.clone(),
            reason,
        });
    }

    if !omitted_by_budget.is_empty() {
        let required = used_chars.saturating_add(omitted_chars);
        let suggested = required.max(budget.saturating_mul(2));
        warnings.push(format!(
            "{} note(s) omitted by budget ({used_chars}/{budget} chars; need ~{required} chars); rerun with --budget {suggested}",
            omitted_by_budget.len()
        ));
    }

    let cap_failed = strict_caps
        && capabilities
            .iter()
            .any(|c| matches!(c.status.as_str(), "UNRESOLVED_CAPABILITY" | "PROBE_FAILED"));

    let receipt = ContextReceipt {
        vault: cfg.vault_root.display().to_string(),
        host: cfg.host.clone(),
        cwd: cwd_canon.display().to_string(),
        facets: active_facets,
        budget_chars: budget,
        used_chars,
        matched_project: matched_project_id,
        global_doc_language,
        project_doc_language,
        ambiguous_matches,
        constraints,
        loaded_ids,
        suppressed_count,
        suppressed_records,
        capabilities,
        conflicts,
        omitted_by_budget,
        missing_required,
        warnings,
    };

    let output = ContextOutput {
        receipt,
        sections,
        previews,
    };

    if format == "json" {
        let json = serde_json::to_string_pretty(&output)
            .map_err(|e| format!("failed to serialize context JSON: {e}"))?;
        println!("{json}");
    } else {
        print!("{}", format_markdown(&output));
    }

    if !output.receipt.missing_required.is_empty() {
        Ok(3)
    } else if cap_failed {
        Ok(4)
    } else {
        Ok(0)
    }
}

fn format_markdown(out: &ContextOutput) -> String {
    let r = &out.receipt;
    let mut s = String::new();
    s.push_str("## Context Receipt\n\n");
    s.push_str(&format!("- vault: `{}`\n", r.vault));
    s.push_str(&format!("- host: `{}`\n", r.host));
    s.push_str(&format!("- cwd: `{}`\n", r.cwd));
    s.push_str(&format!(
        "- matched_project: `{}`\n",
        r.matched_project.as_deref().unwrap_or("none")
    ));
    let project_lang_label = if r.matched_project.is_none() {
        "none"
    } else {
        r.project_doc_language.as_deref().unwrap_or("UNCONFIGURED")
    };
    s.push_str(&format!(
        "- doc_language: global={}, project={}\n",
        r.global_doc_language.as_deref().unwrap_or("UNCONFIGURED"),
        project_lang_label
    ));
    if !r.ambiguous_matches.is_empty() {
        s.push_str(&format!(
            "- ambiguous_matches: {}\n",
            r.ambiguous_matches.join(", ")
        ));
    }
    s.push_str(&format!(
        "- facets: {}\n",
        if r.facets.is_empty() {
            "all".to_string()
        } else {
            r.facets.join(", ")
        }
    ));
    s.push_str(&format!(
        "- budget: {} / {} chars\n",
        r.used_chars, r.budget_chars
    ));
    s.push_str(&format!(
        "- loaded_ids: {}\n",
        if r.loaded_ids.is_empty() {
            "none".to_string()
        } else {
            r.loaded_ids.join(", ")
        }
    ));
    s.push_str(&format!("- suppressed_count: {}\n", r.suppressed_count));
    for sr in &r.suppressed_records {
        s.push_str(&format!("- suppressed: `{}` ({})\n", sr.id, sr.reason));
    }
    s.push_str("- authority_order: user-confirmed > agent-inferred (conflicts surfaced; resolve explicitly)\n");
    s.push_str(&format!(
        "- diagnostics: conflicts={}, omitted_by_budget={}, missing_required={}, warnings={}\n",
        r.conflicts.len(),
        r.omitted_by_budget.len(),
        r.missing_required.len(),
        r.warnings.len()
    ));

    if !r.capabilities.is_empty() {
        s.push_str("- capabilities:\n");
        for cap in &r.capabilities {
            s.push_str(&format!("  - `{}`: **{}**", cap.id, cap.status));
            if let Some(ref probe_out) = cap.probe_output {
                if !probe_out.is_empty() {
                    s.push_str(&format!(" ({probe_out})"));
                }
            }
            s.push('\n');
        }
    }
    for m in &r.missing_required {
        s.push_str(&format!(
            "- MISSING_REQUIRED_RECORD: `{}` ({})\n",
            m.id, m.reason
        ));
    }
    for c in &r.conflicts {
        s.push_str(&format!("- CONFLICT: {c}\n"));
    }
    for o in &r.omitted_by_budget {
        if o.summary.is_empty() {
            s.push_str(&format!(
                "- omitted_by_budget: `{}` (`{}`)\n",
                o.id.as_deref().unwrap_or(&o.path),
                o.path
            ));
        } else {
            s.push_str(&format!(
                "- omitted_by_budget: `{}` — {} (`{}`)\n",
                o.id.as_deref().unwrap_or(&o.path),
                o.summary,
                o.path
            ));
        }
    }
    for w in &r.warnings {
        s.push_str(&format!("- WARN: {w}\n"));
    }

    if !r.constraints.is_empty() {
        s.push_str("\n## Constraints (Always Active)\n\n");
        for c in &r.constraints {
            s.push_str(&format!("- {c}\n"));
        }
    }

    if !r.capabilities.is_empty() {
        s.push_str("\n## Local Capability Bindings\n\n");
        for cap in &r.capabilities {
            s.push_str(&format!("### `{}` — {}\n", cap.id, cap.status));
            if let Some(ref desc) = cap.description {
                s.push_str(&format!("- description: {desc}\n"));
            }
            if let Some(ref host) = cap.host {
                s.push_str(&format!("- host: `{host}`\n"));
            }
            for (k, v) in &cap.meta {
                s.push_str(&format!("- {k}: `{v}`\n"));
            }
            if let Some(ref probe_out) = cap.probe_output {
                if !probe_out.is_empty() {
                    s.push_str(&format!("- probe_output: `{probe_out}`\n"));
                }
            }
            s.push('\n');
        }
    }

    for sec in &out.sections {
        let label = sec.id.as_deref().unwrap_or(&sec.path);
        let auth = sec
            .authority
            .as_deref()
            .map(|a| format!(" [{a}]"))
            .unwrap_or_default();
        s.push_str(&format!("\n## [{}] {label}{auth}\n", sec.section));
        s.push_str(&format!("_path: `{}`_\n", sec.path));
        let mut meta_bits = Vec::new();
        if let Some(ref k) = sec.kind {
            meta_bits.push(format!("kind={k}"));
        }
        if let Some(ref cat) = sec.category {
            meta_bits.push(format!("category={cat}"));
        }
        if let Some(ref sc) = sec.scope {
            meta_bits.push(format!("scope={sc}"));
        }
        if !sec.facets.is_empty() {
            meta_bits.push(format!("facets={}", sec.facets.join(",")));
        }
        if let Some(ref src) = sec.source {
            meta_bits.push(format!("source={src}"));
        }
        if let Some(ref cr) = sec.created {
            meta_bits.push(format!("created={cr}"));
        }
        if let Some(ref up) = sec.updated {
            meta_bits.push(format!("updated={up}"));
        }
        if !meta_bits.is_empty() {
            s.push_str(&format!("_meta: {}_\n", meta_bits.join(" | ")));
        }
        if let Some(ref vr) = sec.visual_ref {
            match &sec.visual_ref_info {
                Some(info) => s.push_str(&format!("_visual_ref: `{vr}` ({info})_\n")),
                None => s.push_str(&format!("_visual_ref: `{vr}`_\n")),
            }
        }
        if let Some(ref sum) = sec.summary {
            s.push_str(&format!("\n> **Summary**: {sum}\n"));
        }
        if !sec.content.is_empty() {
            s.push('\n');
            s.push_str(&sec.content);
            s.push('\n');
        }
    }

    if !out.previews.is_empty() {
        s.push_str("\n## Candidate Previews (Not Loaded)\n\n");
        for p in &out.previews {
            let id = p.id.as_deref().unwrap_or("-");
            s.push_str(&format!(
                "- `{id}` (`{}`): {} — `{}`\n",
                p.kind.as_deref().unwrap_or("doc"),
                p.summary,
                p.path
            ));
        }
    }

    s
}
