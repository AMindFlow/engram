use crate::capture::{
    append_related_section, date, list, resolve_related_links, validate_nested_slug, validate_slug,
    validate_text, validate_text_field, write_doc,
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
    if matches!(kind, "taste" | "capability" | "craft" | "note") {
        validate_nested_slug(slug)?;
    } else {
        validate_slug(slug)?;
    }

    let summary = args
        .get("--summary")
        .map(str::to_string)
        .unwrap_or_else(|| format!("Concise {kind} note for {slug}."));
    let facets = args.csv("--facets");
    let read_when = args.csv("--read-when");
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
    if summary.contains(['\n', '\r']) || summary.chars().count() > 100 {
        return Err("--summary must be a single-line subject label of 1 to 100 characters (put rules in body and triggers in --read-when)".into());
    }
    if matches!(kind, "taste" | "capability" | "craft" | "note") {
        if read_when.is_empty() || read_when.iter().all(|s| s.trim().is_empty()) {
            return Err(format!(
                "new {kind} requires --read-when <trigger> (specify when to open this note and key exclusions)"
            ));
        }
        let leaf = slug.rsplit('/').next().unwrap_or(slug);
        if leaf.eq_ignore_ascii_case("INDEX") {
            return Err("note/topic name cannot be 'INDEX' (reserved for directory index routing)".into());
        }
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
                "# Core Profile & Collaboration Contract\n\n## Identity & Role\n<!-- Who you are working with and enduring context -->\n\n## Communication & Delivery\n<!-- Preferred tone, output density, decision checkpoints -->\n\n## Working Boundaries & Language\n<!-- Non-negotiable boundaries and document language split -->\n".to_string(),
            )
        }
        "taste" => {
            if let Some((domain, topic)) = slug.split_once('/') {
                let id = format!("taste-{domain}-{topic}");
                let rel = Path::new(&norm_rel(&roles.me)).join(domain).join(format!("{topic}.md"));
                (
                    id,
                    rel,
                    format!("# Taste: {domain}/{topic}\n\n## Principles\n<!-- Measurable criteria -->\n\n## Anti-Patterns\n<!-- Specific patterns to reject -->\n\n## Examples\n<!-- Good vs bad concrete references -->\n"),
                )
            } else {
                let bare = slug.strip_prefix("taste-").unwrap_or(slug);
                validate_slug(bare).map_err(|_| "slug is empty or invalid after stripping 'taste-'".to_string())?;
                let id = format!("taste-{bare}");
                let file = format!("taste-{bare}.md");
                (
                    id,
                    Path::new(&norm_rel(&roles.me)).join(file),
                    format!("# Taste: {bare}\n\n## Principles\n<!-- Measurable criteria (e.g., border/shadow/spacing limits); link a >=16x16 asset via visual_ref when visual -->\n\n## Anti-Patterns\n<!-- Specific patterns to reject during review -->\n\n## Examples\n<!-- Good vs bad concrete references -->\n"),
                )
            }
        }
        "capability" => {
            let (id, rel, display_name) = if let Some((domain, topic)) = slug.split_once('/') {
                (
                    format!("cap-{domain}-{topic}"),
                    Path::new(&norm_rel(&roles.env)).join(domain).join(format!("{topic}.md")),
                    format!("{domain}/{topic}"),
                )
            } else {
                let bare = slug.strip_prefix("cap-").unwrap_or(slug);
                validate_slug(bare).map_err(|_| "slug is empty or invalid after stripping 'cap-'".to_string())?;
                (
                    format!("cap-{bare}"),
                    Path::new(&norm_rel(&roles.env)).join(format!("{bare}.md")),
                    bare.to_string(),
                )
            };
            let local_section = if requires_local {
                "\n## Local Binding Contract\n<!-- Keep host-specific instances, paths, and probes in your local engram config (default `~/.config/engram/config.toml`). -->\n"
            } else {
                ""
            };
            (
                id,
                rel,
                format!("# Capability: {display_name}\n\n## Operational Notes\n<!-- Non-secret workflow notes and prerequisites -->\n\n## Quirks & Pitfalls\n<!-- Symptom -> Root cause -> Verified fix -->\n{local_section}"),
            )
        }
        "craft" => {
            let (id, rel, display_name) = if let Some((domain, topic)) = slug.split_once('/') {
                (
                    format!("craft-{domain}-{topic}"),
                    Path::new(&norm_rel(&roles.craft)).join(domain).join(format!("{topic}.md")),
                    format!("{domain}/{topic}"),
                )
            } else {
                let bare = slug.strip_prefix("craft-").unwrap_or(slug);
                validate_slug(bare).map_err(|_| "slug is empty or invalid after stripping 'craft-'".to_string())?;
                (
                    format!("craft-{bare}"),
                    Path::new(&norm_rel(&roles.craft)).join(format!("{bare}.md")),
                    bare.to_string(),
                )
            };
            (
                id,
                rel,
                format!("# Craft: {display_name}\n\n## Symptom & Trigger\n<!-- Observable error signal and trigger condition -->\n\n## Diagnostic Path\n<!-- Ordered elimination steps, never raw log dumps -->\n\n## Root Cause\n<!-- Verified underlying cause -->\n\n## Verified Fix\n<!-- Confirmed resolution and regression guard -->\n"),
            )
        }
        "note" => {
            let (proj_slug, topic) = slug
                .split_once('/')
                .ok_or("new note requires <project-slug>/<topic>")?;
            if topic.eq_ignore_ascii_case("README") {
                return Err("note topic cannot be 'README' (use `engram bind <slug>` for project README)".into());
            }
            let id = format!("note-{proj_slug}-{topic}");
            let rel = Path::new(&norm_rel(&roles.projects))
                .join(proj_slug)
                .join(format!("{topic}.md"));
            (
                id,
                rel,
                format!("# {topic}\n\n## Context\n<!-- Why this topic matters for {proj_slug} -->\n\n## Details\n<!-- Focused rules, decisions, or troubleshooting notes -->\n"),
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
    if matches!(kind, "taste" | "capability" | "craft" | "note")
        && rel_path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.eq_ignore_ascii_case("INDEX.md"))
    {
        return Err("resolved filename cannot be 'INDEX.md' (reserved for directory index routing)".into());
    }
    let vault = Vault::load(&cfg.vault_root, &cfg.vault_config)?;
    if let Some(idxs) = vault.id_index.get(&id) {
        if let Some(conflict) = idxs
            .iter()
            .map(|&i| &vault.docs[i].rel_path)
            .find(|p| p.as_str() != rel_str)
        {
            return Err(format!(
                "id '{id}' already exists in '{conflict}'; pick a distinct slug to avoid ID collision"
            ));
        }
    }
    if !explicit_links.is_empty() {
        let related = resolve_related_links(&vault, &rel_str, &id, &explicit_links, &[])?;
        let is_zh = crate::bind::is_chinese_lang(
            crate::init::extract_global_vault_language(&vault.root_files).as_deref(),
        );
        append_related_section(&mut body, &related, is_zh);
    }

    let inferred_id = crate::vault::path_inferred_id(&rel_str, &cfg.vault_config, kind);
    let mut fm = vec![
        "---".to_string(),
        format!("summary: {}", quote_yaml_scalar(&summary)),
    ];
    if inferred_id.as_deref() != Some(id.as_str()) {
        fm.push(format!("id: {id}"));
    }
    if matches!(kind, "taste" | "capability" | "craft" | "note") && !read_when.is_empty() {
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
    if kind == "capability" && requires_local {
        fm.push("requires_local: true".to_string());
    }
    fm.push("---".to_string());

    let content = format!("{}\n\n{body}", fm.join("\n"));
    validate_text_field("generated document", &content)?;
    let (mut meta, _) = parse(&content, cfg.vault_config.budgets.frontmatter_lines)?;
    let role = crate::vault::detect_role(&rel_str, &cfg.vault_config);
    crate::vault::infer_meta_from_path(&rel_str, role.as_deref(), &cfg.vault_config, &mut meta);
    if meta.id.as_deref() != Some(id.as_str())
        || meta.kind.as_deref() != Some(kind)
        || (!incorporates.is_empty() && meta.incorporates != incorporates)
        || (!supersedes.is_empty() && meta.supersedes != supersedes)
        || meta.visual_ref.as_deref() != visual
    {
        return Err("generated frontmatter round-trip failed".into());
    }

    write_doc(&cfg.vault_root, &rel_path, &id, &content, force, None)?;
    if let Err(e) = crate::index::sync_vault_indexes(cfg) {
        eprintln!(
            "engram: warning: document written, but index sync failed ({e}); run 'engram index' after fixing markers"
        );
    }
    println!("engram-ref: {id}\npath: {}", rel_path.display());
    Ok(0)
}
