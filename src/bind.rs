use crate::{
    capture::{date, list, validate_slug, validate_text, write_doc},
    cli::Args,
    config::ResolvedConfig,
    frontmatter::{parse, quote_yaml_scalar, DocMeta},
    project_match::{inspect, portable},
    Result,
};
use std::{fs, path::Path, time::SystemTime};

fn merge_unique(existing: &[String], additions: &[String]) -> Vec<String> {
    let mut out = existing.to_vec();
    for item in additions {
        if !out.iter().any(|x| x == item) {
            out.push(item.clone());
        }
    }
    out
}

fn check_safe_existing_file(vault_root: &Path, rel: &Path) -> Result<bool> {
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

    let abs = config.vault_root.join(&rel);
    let existing: Option<(DocMeta, String)> = if exists {
        let raw = fs::read_to_string(&abs)
            .map_err(|e| format!("failed to read existing overlay '{}': {e}", rel.display()))?;
        match parse(&raw, config.vault_config.budgets.frontmatter_lines) {
            Ok((meta, body_start)) => {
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
    let default_summary = format!("Personal overlay and bindings for {} ({kind})", args.slug);
    let summary = args
        .get("--summary")
        .or_else(|| existing.as_ref().and_then(|(m, _)| m.summary.as_deref()))
        .unwrap_or(&default_summary);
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

    let (caps, applies, constraints, body) = if update {
        let (old_meta, old_body) = existing.as_ref().unwrap();
        (
            merge_unique(&old_meta.requires_cap, &new_caps),
            merge_unique(&old_meta.applies, &new_applies),
            merge_unique(&old_meta.constraints, new_constraints),
            if old_body.trim().is_empty() {
                format!("\n# {}\n", args.slug)
            } else {
                let trimmed = old_body.trim_end();
                if old_body.starts_with('\n') {
                    format!("{trimmed}\n")
                } else {
                    format!("\n{trimmed}\n")
                }
            },
        )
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
        (
            new_caps,
            new_applies,
            new_constraints.to_vec(),
            format!("\n# {}\n", args.slug),
        )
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

    let updated = date(SystemTime::now())?;
    let mut fm = vec![
        "---".to_string(),
        format!("id: {id}"),
        "kind: project".to_string(),
        format!("type: {kind}"),
        format!("status: {status}"),
        format!("match: {}", list(&rules)),
        format!("requires_cap: {}", list(&caps)),
        format!("applies: {}", list(&applies)),
        format!("constraints: {}", list(&constraints)),
        format!("summary: {}", quote_yaml_scalar(summary)),
    ];
    if update {
        if let Some((ref old_meta, _)) = existing {
            render_preserved_fields(old_meta, &mut fm);
        }
    }
    fm.push(format!("updated: {updated}"));
    fm.push("---".to_string());

    let content = format!("{}\n{body}", fm.join("\n"));
    let (meta, _) = parse(&content, config.vault_config.budgets.frontmatter_lines)?;
    if meta.id.as_deref() != Some(&id)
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
    println!("engram-ref: {id}\npath: {}", rel.display());
    Ok(0)
}
