use crate::capture::{date, list, validate_slug, validate_text, write_doc};
use crate::cli::Args;
use crate::config::ResolvedConfig;
use crate::frontmatter::{parse, quote_yaml_scalar};
use crate::vault::norm_rel;
use crate::Result;
use std::path::Path;
use std::time::SystemTime;

pub(crate) fn run(args: &Args, cfg: &ResolvedConfig) -> Result<u8> {
    let kind = args.new_kind.as_str();
    let slug = args.slug.as_str();
    validate_slug(slug)?;

    let summary = args
        .get("--summary")
        .map(str::to_string)
        .unwrap_or_else(|| format!("Concise {kind} note for {slug}."));
    let facets = args.csv("--facets");
    let mut read_when = args.csv("--read-when");
    let requires_local = args.flag("--requires-local");
    let force = args.flag("--force");

    validate_text(&summary).map_err(|e| format!("--summary: {e}"))?;
    if summary.contains(['\n', '\r']) || summary.chars().count() > 160 {
        return Err("--summary must be a single line of 1 to 160 characters".into());
    }
    for item in facets.iter().chain(&read_when) {
        validate_text(item).map_err(|e| format!("metadata: {e}"))?;
    }

    let today = date(SystemTime::now())?;
    let roles = &cfg.vault_config.roles;

    let (id, rel_path, body) = match kind {
        "core" => {
            let id = if slug == "core" { "core".to_string() } else { format!("core-{slug}") };
            let file = if slug == "core" { "CORE.md".to_string() } else { format!("{slug}.md") };
            (
                id,
                Path::new(&norm_rel(&roles.me)).join(file),
                "# Core Profile & Collaboration Contract\n\n## Communication Contract\n- \n\n## Workflow Rhythm\n- \n\n## Red Lines\n- \n".to_string(),
            )
        }
        "taste" => {
            let bare = slug.strip_prefix("taste-").unwrap_or(slug);
            validate_slug(bare)?;
            let id = format!("taste-{bare}");
            let file = format!("taste-{bare}.md");
            if read_when.is_empty() {
                read_when.push(format!("When working on {bare} design or review"));
            }
            (
                id,
                Path::new(&norm_rel(&roles.me)).join(file),
                format!("# Taste: {bare}\n\n## Principles\n- \n\n## Anti-Patterns\n- \n\n## Examples\n- \n"),
            )
        }
        "capability" => {
            let bare = slug.strip_prefix("cap-").unwrap_or(slug);
            validate_slug(bare)?;
            let id = format!("cap-{bare}");
            let file = format!("{bare}.md");
            if read_when.is_empty() {
                read_when.push(format!("When using or verifying capability {bare}"));
            }
            (
                id,
                Path::new(&norm_rel(&roles.env)).join(file),
                format!("# Capability: {bare}\n\n## Operational Notes\n- \n\n## Quirks & Pitfalls\n- Symptom -> Root cause -> Verified fix\n\n## Local Binding Contract\n- Keep host-specific instances, paths, and probes in `~/.config/engram/config.toml`.\n"),
            )
        }
        "craft" => {
            let bare = slug.strip_prefix("craft-").unwrap_or(slug);
            validate_slug(bare)?;
            let id = format!("craft-{bare}");
            let file = format!("{bare}.md");
            if read_when.is_empty() {
                read_when.push(format!("When debugging or implementing {bare}"));
            }
            (
                id,
                Path::new(&norm_rel(&roles.craft)).join(file),
                format!("# Craft: {bare}\n\n## Symptom & Trigger\n- \n\n## Diagnostic Path\n1. \n\n## Root Cause\n- \n\n## Verified Fix\n- \n"),
            )
        }
        "draft" => {
            let day_compact = today.replace('-', "");
            let id = format!("draft-{day_compact}-{slug}");
            let file = format!("{today}-{slug}.md");
            (
                id,
                Path::new(&norm_rel(&roles.workbench)).join("drafts").join(file),
                format!("# {slug}\n\n## TL;DR & Decisions\n- \n\n## Context\n- \n\n## Details\n- \n"),
            )
        }
        "brief" => {
            let day_compact = today.replace('-', "");
            let id = format!("brief-{day_compact}-{slug}");
            let file = format!("{today}-{slug}.md");
            (
                id,
                Path::new(&norm_rel(&roles.workbench)).join("briefs").join(file),
                format!("# {slug}\n\n## TL;DR & Decisions\n- \n\n## Summary\n- \n\n## Follow-Ups\n- \n"),
            )
        }
        other => return Err(format!("invalid kind '{other}'")),
    };

    let mut fm = vec![
        "---".to_string(),
        format!("id: {id}"),
        format!("kind: {kind}"),
        format!("summary: {}", quote_yaml_scalar(&summary)),
    ];
    if matches!(kind, "taste" | "capability" | "craft") {
        fm.push(format!("read_when: {}", list(&read_when)));
    }
    if !facets.is_empty() {
        fm.push(format!("facets: {}", list(&facets)));
    }
    if kind == "capability" {
        fm.push(format!("requires_local: {requires_local}"));
    }
    if matches!(kind, "draft" | "brief") {
        fm.push(format!("created: {today}"));
        fm.push("status: draft".to_string());
    } else {
        fm.push(format!("updated: {today}"));
    }
    fm.push("---".to_string());

    let content = format!("{}\n\n{body}", fm.join("\n"));
    let (meta, _) = parse(&content, cfg.vault_config.budgets.frontmatter_lines)?;
    if meta.id.as_deref() != Some(id.as_str()) || meta.kind.as_deref() != Some(kind) {
        return Err("generated frontmatter round-trip failed".into());
    }

    write_doc(&cfg.vault_root, &rel_path, &id, &content, force, None)?;
    println!("engram-ref: {id}\npath: {}", rel_path.display());
    Ok(0)
}
