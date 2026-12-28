use crate::cli::Args;
use crate::config::ResolvedConfig;
use crate::vault::Vault;
use crate::Result;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Serialize)]
pub struct InboxAtomItem {
    pub id: String,
    pub path: String,
    pub authority: String,
    pub facets: Vec<String>,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ExistingTarget {
    pub id: String,
    pub kind: String,
    pub path: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct InboxGroup {
    pub scope: String,
    pub category: String,
    pub count: usize,
    pub ready_to_distill: bool,
    pub existing_targets: Vec<ExistingTarget>,
    pub suggested_next: String,
    pub atoms: Vec<InboxAtomItem>,
}

#[derive(Debug, Clone, Serialize)]
pub struct InboxReport {
    pub vault: String,
    pub host: String,
    pub curated_counts: BTreeMap<String, usize>,
    pub inbox_pending_atoms: usize,
    pub suppressed_distilled_atoms: usize,
    pub undocumented_capabilities: Vec<String>,
    pub groups: Vec<InboxGroup>,
}

pub fn collect_undocumented_capabilities(
    cfg: &ResolvedConfig,
    vault: &Vault,
) -> Vec<String> {
    let mut candidates = BTreeSet::new();
    for id in cfg.capabilities.keys() {
        candidates.insert(id.clone());
    }
    for doc in &vault.docs {
        if doc.meta.kind.as_deref() != Some("atom") || doc.frontmatter_error.is_some() {
            continue;
        }
        if doc.meta.is_inactive() {
            continue;
        }
        if doc.meta.id.as_deref().is_some_and(|id| vault.is_suppressed(id)) {
            continue;
        }
        if let Some(cap_id) = doc.meta.scope.as_deref().and_then(|s| s.strip_prefix("cap:")) {
            if !cap_id.is_empty() {
                candidates.insert(cap_id.to_string());
            }
        }
    }
    candidates
        .into_iter()
        .filter(|cap_id| {
            vault
                .find_unique(cap_id)
                .filter(|d| {
                    d.active()
                        && d.kind() == "capability"
                        && !d.meta.id.as_deref().is_some_and(|id| vault.is_suppressed(id))
                })
                .is_none()
        })
        .collect()
}

pub fn count_pending_atoms(vault: &Vault) -> usize {
    vault
        .docs
        .iter()
        .filter(|d| {
            d.meta.kind.as_deref() == Some("atom")
                && d.frontmatter_error.is_none()
                && !d.meta.is_inactive()
                && !d.meta.id.as_deref().is_some_and(|id| vault.is_suppressed(id))
        })
        .count()
}

pub fn build_report(cfg: &ResolvedConfig) -> Result<InboxReport> {
    let vault = Vault::load(&cfg.vault_root, &cfg.vault_config)?;
    let mut curated_counts = BTreeMap::new();
    for k in ["core", "taste", "capability", "craft", "project", "note", "draft", "brief"] {
        curated_counts.insert(k.to_string(), 0usize);
    }
    let mut inbox_pending_atoms = 0usize;
    let mut suppressed_distilled_atoms = 0usize;
    let mut grouped: BTreeMap<(String, String), Vec<InboxAtomItem>> = BTreeMap::new();

    for doc in &vault.docs {
        if doc.frontmatter_error.is_some() {
            continue;
        }
        let kind = doc.kind();
        if kind == "atom" {
            let suppressed = doc.meta.is_inactive()
                || doc.meta.id.as_deref().is_some_and(|id| vault.is_suppressed(id));
            if suppressed {
                suppressed_distilled_atoms += 1;
            } else {
                inbox_pending_atoms += 1;
                let scope = doc.meta.scope.clone().unwrap_or_else(|| "unknown".into());
                let category = doc.meta.category.clone().unwrap_or_else(|| "unknown".into());
                grouped
                    .entry((scope, category))
                    .or_default()
                    .push(InboxAtomItem {
                        id: doc.meta.id.clone().unwrap_or_else(|| doc.rel_path.clone()),
                        path: doc.rel_path.clone(),
                        authority: doc.meta.authority.clone().unwrap_or_default(),
                        facets: doc.meta.facets.clone(),
                        summary: doc.meta.summary.clone().unwrap_or_default(),
                    });
            }
        } else if !doc.meta.is_inactive()
            && !doc.meta.id.as_deref().is_some_and(|id| vault.is_suppressed(id))
        {
            if let Some(count) = curated_counts.get_mut(kind) {
                *count += 1;
            }
        }
    }

    let undocumented_capabilities = collect_undocumented_capabilities(cfg, &vault);
    let mut groups = Vec::new();
    for ((scope, category), mut atoms) in grouped {
        atoms.sort_by(|a, b| a.id.cmp(&b.id));
        let count = atoms.len();
        let ready_to_distill = count >= 3;
        let existing_targets = find_existing_targets(&vault, &scope, &category, &atoms);
        let suggested_next = suggest_next(&scope, &category, &existing_targets);
        groups.push(InboxGroup {
            scope,
            category,
            count,
            ready_to_distill,
            existing_targets,
            suggested_next,
            atoms,
        });
    }

    Ok(InboxReport {
        vault: cfg.vault_root.display().to_string(),
        host: cfg.host.clone(),
        curated_counts,
        inbox_pending_atoms,
        suppressed_distilled_atoms,
        undocumented_capabilities,
        groups,
    })
}

fn find_existing_targets(
    vault: &Vault,
    scope: &str,
    category: &str,
    atoms: &[InboxAtomItem],
) -> Vec<ExistingTarget> {
    let mut out = Vec::new();
    if let Some(target_id) = scope
        .strip_prefix("cap:")
        .or_else(|| scope.strip_prefix("repo:"))
    {
        if let Some(doc) = vault.find_unique(target_id).filter(|d| d.active()) {
            out.push(ExistingTarget {
                id: doc.meta.id.clone().unwrap_or_else(|| doc.rel_path.clone()),
                kind: doc.kind().to_string(),
                path: doc.rel_path.clone(),
            });
        }
        return out;
    }

    let atom_facets: BTreeSet<String> = atoms
        .iter()
        .flat_map(|a| a.facets.iter().map(|f| f.to_ascii_lowercase()))
        .collect();
    let wanted_kinds: &[&str] = match category {
        "taste" => &["taste"],
        "pitfall" | "decision" => &["craft"],
        "env" => &["capability"],
        _ => &["taste", "craft"],
    };
    for doc in &vault.docs {
        if !doc.active() || doc.meta.id.as_deref().is_some_and(|id| vault.is_suppressed(id)) {
            continue;
        }
        if !wanted_kinds.contains(&doc.kind()) {
            continue;
        }
        let overlap = doc
            .meta
            .facets
            .iter()
            .any(|f| atom_facets.contains(&f.to_ascii_lowercase()));
        if overlap {
            out.push(ExistingTarget {
                id: doc.meta.id.clone().unwrap_or_else(|| doc.rel_path.clone()),
                kind: doc.kind().to_string(),
                path: doc.rel_path.clone(),
            });
        }
    }
    out
}

fn suggest_next(scope: &str, category: &str, existing: &[ExistingTarget]) -> String {
    if let Some(cap_id) = scope.strip_prefix("cap:") {
        if let Some(target) = existing.first() {
            return format!(
                "Update '{}' ({}) and add distilled obs IDs to incorporates:",
                target.id, target.path
            );
        }
        let bare = cap_id.strip_prefix("cap-").unwrap_or(cap_id);
        return format!(
            "engram new capability {bare} --requires-local --summary \"...\" --body-file <notes.md> --incorporates <obs-ids>"
        );
    }
    if let Some(repo_id) = scope.strip_prefix("repo:") {
        let bare = repo_id.strip_prefix("proj-").unwrap_or(repo_id);
        if let Some(target) = existing.first() {
            let slug = std::path::Path::new(&target.path)
                .parent()
                .and_then(|p| p.file_name())
                .and_then(|s| s.to_str())
                .filter(|s| !s.is_empty())
                .unwrap_or(bare);
            return format!(
                "Apply Stranger Test (repo-needed specs -> repo, then set status: archived); distill owner/project context into '{}' ({}) or a focused 'engram new note {slug}/<topic> --facets <csv>'",
                target.id, target.path
            );
        }
        return format!("engram bind {bare} --cwd <repo-path> --notes \"...\"");
    }
    let dest_hint = match category {
        "taste" => "10-me/<topic>",
        "env" => "20-env/<name> (engram new capability <name>)",
        "pitfall" | "decision" => "30-craft/<topic>",
        _ => "10-me/<topic> or 30-craft/<topic>",
    };
    if let Some(target) = existing.first() {
        return format!(
            "Triage each atom: repo-only spec -> move to repo & set status: archived; cross-project -> revise superseded curated doc in place, merge into focused topic doc (e.g. '{}' at {}), split a new {dest_hint} note, or keep observing (never dump heterogeneous atoms into CORE.md)",
            target.id, target.path
        );
    }
    format!(
        "Triage each atom: repo-only spec -> move to repo & set status: archived; cross-project -> create a focused topic note ({dest_hint}) with --incorporates <obs-ids>, or keep observing (never dump heterogeneous atoms into CORE.md)"
    )
}

pub(crate) fn run(args: &Args, cfg: &ResolvedConfig) -> Result<u8> {
    let format = args.get("--format").unwrap_or("text");
    let report = build_report(cfg)?;
    if format == "json" {
        let json = serde_json::to_string_pretty(&report)
            .map_err(|e| format!("failed to serialize inbox report: {e}"))?;
        println!("{json}");
        return Ok(0);
    }

    println!("vault: {}", report.vault);
    println!("host: {}", report.host);
    let curated_line = report
        .curated_counts
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join(", ");
    println!("curated: {curated_line}");
    println!(
        "atoms: {} pending, {} distilled/suppressed",
        report.inbox_pending_atoms, report.suppressed_distilled_atoms
    );
    if !report.undocumented_capabilities.is_empty() {
        println!(
            "undocumented capabilities (missing 20-env card): {}",
            report.undocumented_capabilities.join(", ")
        );
    }
    if report.groups.is_empty() {
        println!("inbox: empty (no pending atoms)");
        return Ok(0);
    }
    println!("\npending clusters:");
    for g in &report.groups {
        let ready = if g.ready_to_distill { " [READY_TO_DISTILL]" } else { "" };
        println!("  - {} / {} ({} atom(s)){ready}", g.scope, g.category, g.count);
        for a in &g.atoms {
            println!("      * {} [{}] — {} ({})", a.id, a.authority, a.summary, a.path);
        }
        if !g.existing_targets.is_empty() {
            let tgts = g
                .existing_targets
                .iter()
                .map(|t| format!("{} ({})", t.id, t.path))
                .collect::<Vec<_>>()
                .join(", ");
            println!("      existing: {tgts}");
        }
        println!("      next: {}", g.suggested_next);
    }
    Ok(0)
}
