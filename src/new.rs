use crate::capture::{
    append_related_section, date, list, resolve_related_links, validate_slug, validate_text,
    validate_text_field, write_doc,
};
use crate::cli::Args;
use crate::config::{expand_path_vars, ResolvedConfig};
use crate::frontmatter::{parse, quote_yaml_scalar};
use crate::vault::{inspect_visual_asset, norm_rel, visual_ref, Vault};
use crate::Result;
use std::fs;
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
    let incorporates = args.csv("--incorporates");
    let supersedes = args.csv("--supersedes");
    let explicit_links = args.csv("--link");
    let visual = args.get("--visual-ref");
    let requires_local = args.flag("--requires-local");
    let force = args.flag("--force");
    let custom_body = match args.get("--body-file") {
        Some(path) => {
            let expanded = expand_path_vars(path);
            Some(fs::read_to_string(&expanded).map_err(|e| format!("body file '{expanded}': {e}"))?)
        }
        None => args.get("--body").map(str::to_string),
    };

    validate_text(&summary).map_err(|e| format!("--summary: {e}"))?;
    if summary.contains(['\n', '\r']) || summary.chars().count() > 160 {
        return Err("--summary must be a single line of 1 to 160 characters".into());
    }
    for item in facets.iter().chain(&read_when) {
        validate_text(item).map_err(|e| format!("metadata: {e}"))?;
    }
    for (flag, items) in [
        ("--incorporates", &incorporates),
        ("--supersedes", &supersedes),
        ("--link", &explicit_links),
    ] {
        for item in items {
            validate_text_field(flag, item)?;
            if item.contains(['\n', '\r']) {
                return Err(format!("{flag} must use a single line"));
            }
        }
    }
    if let Some(ref b) = custom_body {
        validate_text_field(if args.flag("--body-file") { "--body-file" } else { "--body" }, b)?;
    }
    if let Some(target) = visual {
        validate_text_field("--visual-ref", target)?;
        if target.contains(['\n', '\r']) {
            return Err("--visual-ref must use a single line".into());
        }
        let abs = visual_ref(&cfg.vault_root, target, &cfg.vault_config.roles.captures)?;
        let info = inspect_visual_asset(&abs);
        if info.is_tiny_placeholder() {
            if let (Some(w), Some(h)) = (info.width, info.height) {
                eprintln!(
                    "engram: warning: visual_ref '{target}' is a tiny placeholder ({w}x{h} px); not sufficient for visual review"
                );
            }
        }
    }

    let today = date(SystemTime::now())?;
    let roles = &cfg.vault_config.roles;

    let (id, rel_path, body) = match kind {
        "core" => {
            if slug != "core" {
                eprintln!(
                    "engram: note: normalizing core note to {}/CORE.md (id: core)",
                    norm_rel(&roles.me)
                );
            }
            (
                "core".to_string(),
                Path::new(&norm_rel(&roles.me)).join("CORE.md"),
                "# Core Profile & Collaboration Contract\n\n## Communication Contract\n<!-- Preferred tone, output density, decision checkpoints -->\n\n## Workflow Rhythm\n<!-- Fast-path vs rigorous gates -->\n\n## Red Lines\n<!-- Non-negotiable privacy, sync, and safety boundaries -->\n".to_string(),
            )
        }
        "taste" => {
            let bare = slug.strip_prefix("taste-").unwrap_or(slug);
            validate_slug(bare).map_err(|_| "slug is empty or invalid after stripping 'taste-'".to_string())?;
            let id = format!("taste-{bare}");
            let file = format!("taste-{bare}.md");
            if read_when.is_empty() {
                read_when.push(format!("When working on {bare} design or review"));
            }
            (
                id,
                Path::new(&norm_rel(&roles.me)).join(file),
                format!("# Taste: {bare}\n\n## Principles\n<!-- Measurable criteria (e.g., border/shadow/spacing limits); link a >=16x16 asset via visual_ref when visual -->\n\n## Anti-Patterns\n<!-- Specific patterns to reject during review -->\n\n## Examples\n<!-- Good vs bad concrete references -->\n"),
            )
        }
        "capability" => {
            let bare = slug.strip_prefix("cap-").unwrap_or(slug);
            validate_slug(bare).map_err(|_| "slug is empty or invalid after stripping 'cap-'".to_string())?;
            let id = format!("cap-{bare}");
            let file = format!("{bare}.md");
            if read_when.is_empty() {
                read_when.push(format!("When using or verifying capability {bare}"));
            }
            let local_section = if requires_local {
                "\n## Local Binding Contract\n<!-- Keep host-specific instances, paths, and probes in your local engram config (default `~/.config/engram/config.toml`). -->\n"
            } else {
                ""
            };
            (
                id,
                Path::new(&norm_rel(&roles.env)).join(file),
                format!("# Capability: {bare}\n\n## Operational Notes\n<!-- Non-secret workflow notes and prerequisites -->\n\n## Quirks & Pitfalls\n<!-- Symptom -> Root cause -> Verified fix -->\n{local_section}"),
            )
        }
        "craft" => {
            let bare = slug.strip_prefix("craft-").unwrap_or(slug);
            validate_slug(bare).map_err(|_| "slug is empty or invalid after stripping 'craft-'".to_string())?;
            let id = format!("craft-{bare}");
            let file = format!("{bare}.md");
            if read_when.is_empty() {
                read_when.push(format!("When debugging or implementing {bare}"));
            }
            (
                id,
                Path::new(&norm_rel(&roles.craft)).join(file),
                format!("# Craft: {bare}\n\n## Symptom & Trigger\n<!-- Observable error signal and trigger condition -->\n\n## Diagnostic Path\n<!-- Ordered elimination steps, never raw log dumps -->\n\n## Root Cause\n<!-- Verified underlying cause -->\n\n## Verified Fix\n<!-- Confirmed resolution and regression guard -->\n"),
            )
        }
        "draft" => {
            let day_compact = today.replace('-', "");
            let id = format!("draft-{day_compact}-{slug}");
            let file = format!("{today}-{slug}.md");
            (
                id,
                Path::new(&norm_rel(&roles.workbench)).join("drafts").join(file),
                format!("# {slug}\n\n## TL;DR & Decisions\n<!-- Top-screen decisions needed -->\n\n## Context\n<!-- Problem statement and constraints -->\n\n## Details\n<!-- Proposed design and trade-offs -->\n"),
            )
        }
        "brief" => {
            let day_compact = today.replace('-', "");
            let id = format!("brief-{day_compact}-{slug}");
            let file = format!("{today}-{slug}.md");
            (
                id,
                Path::new(&norm_rel(&roles.workbench)).join("briefs").join(file),
                format!("# {slug}\n\n## TL;DR & Decisions\n<!-- Key outcomes and items requiring confirmation -->\n\n## Summary\n<!-- Concise factual summary -->\n\n## Follow-Ups\n<!-- Next actions -->\n"),
            )
        }
        other => return Err(format!("invalid kind '{other}'")),
    };

    let mut body = if let Some(b) = custom_body {
        let mut s = b;
        if !s.is_empty() && !s.ends_with('\n') {
            s.push('\n');
        }
        s
    } else {
        body
    };
    let rel_str = rel_path.to_string_lossy().replace('\\', "/");
    if !explicit_links.is_empty() {
        let vault = Vault::load(&cfg.vault_root, &cfg.vault_config)?;
        let related = resolve_related_links(&vault, &rel_str, &id, &explicit_links, &[])?;
        append_related_section(&mut body, &related);
    }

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
    if !incorporates.is_empty() {
        fm.push(format!("incorporates: {}", list(&incorporates)));
    }
    if !supersedes.is_empty() {
        fm.push(format!("supersedes: {}", list(&supersedes)));
    }
    if let Some(target) = visual {
        fm.push(format!("visual_ref: {}", quote_yaml_scalar(target)));
    }
    if kind == "capability" {
        fm.push(format!("requires_local: {requires_local}"));
    }
    if kind == "draft" {
        fm.push(format!("created: {today}"));
        fm.push("status: draft".to_string());
    } else if kind == "brief" {
        fm.push(format!("created: {today}"));
        fm.push("status: pending-review".to_string());
    } else {
        fm.push(format!("updated: {today}"));
    }
    fm.push("---".to_string());

    let content = format!("{}\n\n{body}", fm.join("\n"));
    validate_text_field("generated document", &content)?;
    let (meta, _) = parse(&content, cfg.vault_config.budgets.frontmatter_lines)?;
    if meta.id.as_deref() != Some(id.as_str())
        || meta.kind.as_deref() != Some(kind)
        || (!incorporates.is_empty() && meta.incorporates != incorporates)
        || (!supersedes.is_empty() && meta.supersedes != supersedes)
        || meta.visual_ref.as_deref() != visual
    {
        return Err("generated frontmatter round-trip failed".into());
    }

    write_doc(&cfg.vault_root, &rel_path, &id, &content, force, None)?;
    println!("engram-ref: {id}\npath: {}", rel_path.display());
    Ok(0)
}
