use crate::cli::Args;
use crate::config::expand_path_vars;
use crate::Result;
use std::fs;
use std::path::Path;

const DEFAULT_ENGRAM_TOML: &str = r#"version = 1

[roles]
atoms = "00-inbox/atoms"
captures = "00-inbox/captures"
me = "10-me"
env = "20-env"
craft = "30-craft"
projects = "40-projects"
workbench = "50-workbench"
archive = "90-archive"
assets = "99-assets"

[ignore]
dirs = [".obsidian", ".trash", ".git", "00-inbox/captures", "90-archive", "99-assets"]

[budgets]
core_lines = 120
doc_lines = 150
atom_lines = 100
frontmatter_lines = 20
default_context_chars = 28000
"#;

const DEFAULT_AGENTS_MD: &str = r#"# Personal Knowledge Vault (`engram`)

This directory is a local personal knowledge vault managed by `engram`. Users may keep it local-only or sync it across devices via any sync tool; to every agent harness, it is simply an additional managed local directory.

## Document Language

- **Global vault language**: __GLOBAL_DOC_LANGUAGE__
- **Per-project language**: Before starting each new project, confirm the project's document language with the user (aligning repo docs / `managit --documentation-language` and `40-projects/<slug>/` + `repo:<id>` notes) and record it via `engram bind <slug> --doc-lang "<language>"`.
- **What stays portable**: Keep root `AGENTS.md` in English, keep YAML frontmatter keys/enums, stable IDs (`proj-...`, `cap-...`, `obs-...`), and lowercase ASCII hyphenated filenames portable; write note prose (`summary`, headings, explanations, checklists, and examples) in the agreed language.

## Hard Boundaries

- **No Git at vault root**: Do not run `git init` inside this directory unless explicitly asked.
- **Captures are private**: Never scan, list, or read `00-inbox/captures/` unless the user explicitly names a specific file.
- **No secrets or machine-private bindings in vault**: Store machine-specific local host/container bindings in `~/.config/engram/config.toml` (outside any synced vault).
- **Smart curated-note governance**: Create passive repo overlays (`engram bind`) on first work in an unbound repo, and scaffold missing `20-env/<cap>.md` capability cards (`engram new capability --body-file ...`) when active capabilities lack docs. Synthesize verified multi-step debugging playbooks (`30-craft/`) and distill pending inbox clusters (`engram inbox`) into rich, cross-linked Obsidian docs using `incorporates: [obs-...]` when a cluster reaches >=3 atoms or when the user asks to organize notes. Never silently overwrite or delete existing human-edited notes in `10-me/`, `20-env/`, `30-craft/`, or `40-projects/` without user confirmation.
- **No recursive link traversal**: Ordinary Markdown links in note bodies are for human discovery ONLY. Never automatically traverse linked notes into agent context. Expand context only via explicit frontmatter bindings (`requires_cap`, `applies`, `visual_ref`) or matched `read_when` triggers.
- **Code belongs in repos**: Product specs and transient git progress live in code repositories, not duplicated here.

## Primary CLI Workflow

- Load context: `engram context [--cwd <repo-path> | --project <slug|id>] --facets <ui,review,verify,cua,code,...> [--require <obs-id>] [--probe] [--strict-caps]`
- Capture observation (human-readable slug + links): `engram capture --category <feedback|taste|pitfall|env|decision> --authority <user-confirmed|agent-inferred> --scope <global|repo:<id>|cap:<id>> --slug <short-ascii-slug> --summary "<one-liner>" --facets <csv> [--link <id[,id]>] [--body-file <path> | --body "<structured markdown>"]`
- Inspect distillation backlog: `engram inbox [--format text|json]`
- Create complete curated note (supports 2-level `<domain>/<topic>` splitting; never leave hollow stubs): `engram new <core|taste|capability|craft|note|draft|brief> <slug|domain/slug|proj/topic> [--summary "..."] [--facets <csv>] [--incorporates <obs-ids>] [--link <id[,id]>] [--requires-local] [--body-file <path> | --body "..."]`
  - Exact paths: `core` -> `10-me/CORE.md`, `taste` -> `10-me/taste-<slug>.md` or `10-me/<domain>/<topic>.md`, `capability` -> `20-env/...`, `craft` -> `30-craft/...`, `note <proj>/<topic>` -> `40-projects/<proj>/<topic>.md`.
- Incrementally merge new notes/atoms into an existing curated note (lossless prose & metadata): `engram merge <target-id> [--facets <csv>] [--incorporates <obs-ids>] [--link <id[,id]>] [--append-file <path> | --append "<md>"]`
- Bind/update repo or infra overlay passively: `engram bind <slug> [--cwd <repo-path>] [--type repo|infra] [--cap <id[,id]>] [--apply <id[,id]>] [--constraint "<text>"] [--doc-lang "<language>"] [--notes "..."] [--update]`
- Validate vault & local capabilities: `engram check --strict` and `engram doctor [--probe] [--strict-caps]`

## Human-First Obsidian Standard

Write every note for a human opening Obsidian 3 months later:
- Always include context/why, concrete rules or commands, numbered troubleshooting checklists, and real before/after examples — never 1-sentence machine crumbs or unfilled `<!-- ... -->` placeholders.
- Link related notes via standard relative Markdown links (`[label](../path/file.md)`) or `--link <id>` so Obsidian Graph View stays connected.
- **Zero-plumbing & silent human replies**: Routine note updates are **silent by default** — NEVER append repetitive "I saved that to your notes" chatter after normal turns, and NEVER mention `engram` CLI subcommands, receipt fields (`budget`, `conflicts`, `UNCONFIGURED`, `doc_language`), soft internal jargon (`frontmatter`, `read trigger`, `"N Markdown files"`), or raw `obs-...` / `engram-ref:` IDs. Match the user's register (for everyday/non-technical users, lead concisely in 2–3 sentences with what changed, how to try it, and any caveat). Only mention notes when confirming global/project document language (never stamp `--doc-lang` without user confirmation), resolving a conflict, or answering direct questions about notes. When a user correction supersedes an older curated clause, revise the obsolete clause in place rather than leaving contradictory rules side by side.

## What Must Be Recorded

Record concise notes immediately (via `engram capture`) whenever any of these occurs:

- **Verified pitfalls (`pitfall`)**: Counter-intuitive failures, toolchain/platform quirks — include **Symptom -> Root cause -> Verified fix**.
- **Troubleshooting paths (`pitfall` / `craft`)**: Reusable diagnostic order that rules out false leads (elimination steps, never raw log dumps).
- **User corrections & taste (`feedback` / `taste`)**: Direct corrections, workflow preferences, or aesthetic rules (durable product-specific UI specs belong in the repo's `docs/specs/`).
- **Environment discoveries (`env`)**: Non-secret abstract host/container/CUA notes (host-private bindings go in `~/.config/engram/config.toml`).
- **Cross-session decisions (`decision`)**: Non-obvious "why A over B" choices likely to be re-litigated later.

**Do NOT record**: repo-searchable code facts (`rg` / `git log`), unverified guesses, secrets, or hardcoded user home paths.

## Manual Fallback (when `engram` is unavailable)

1. If `10-me/CORE.md` exists, read it first.
2. Preview at most 20 lines of YAML frontmatter (`summary`, `read_when`) before reading deeper notes:
   ```sh
   awk 'NR==1 && $0!="---"{exit} NR<=20{print} NR>1 && $0=="---"{exit}' <candidate.md>
   ```
3. Check `00-inbox/atoms/` for recent `user-confirmed` notes matching the active scope/facets before review or verification.

## Format Conventions

- Lowercase ASCII names with hyphens (exception: `10-me/CORE.md` L0 anchor); standard relative Markdown links (`[label](../path/file.md)`).
- **Path-first minimal frontmatter & splitting**: Do not repeat in YAML what `path/filename` already encodes (`id`, `kind`, `category`, `created`, default `scope: global`/`type: repo`/`status: active`). Explicit `id:` stays supported when moving or pinning files. Keep each doc single-topic and split growing areas into `10-me/<topic>.md`, `20-env/<domain>/<topic>.md`, `30-craft/<domain>/<topic>.md`, or `40-projects/<slug>/<topic>.md`.
"#;

const OBSIDIAN_APP_JSON: &str = r#"{
  "trashOption": "local",
  "alwaysUpdateLinks": true,
  "useMarkdownLinks": true,
  "newLinkFormat": "relative"
}
"#;

const ROLE_DIRS: &[&str] = &[
    "00-inbox/atoms",
    "00-inbox/captures",
    "10-me",
    "20-env",
    "30-craft",
    "40-projects",
    "50-workbench/briefs",
    "50-workbench/drafts",
    "90-archive",
    "99-assets",
];

const UNCONFIGURED_GLOBAL_LANG: &str =
    "TBD (confirm with the user after installing engram and before writing the first global vault note, then replace TBD here with the agreed language, e.g., 中文 or English).";

pub(crate) fn is_doc_language_placeholder(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return true;
    }
    let lower = trimmed.to_ascii_lowercase();
    if matches!(lower.as_str(), "unconfigured" | "unset" | "none") {
        return true;
    }
    if let Some(rest) = lower.strip_prefix("tbd") {
        return rest.is_empty() || !rest.chars().next().is_some_and(|c| c.is_ascii_alphanumeric());
    }
    false
}

pub(crate) fn validate_doc_language(field: &str, raw: &str) -> Result<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.contains(['\n', '\r']) || trimmed.chars().count() > 64 {
        return Err(format!("{field} must be a single line of 1 to 64 characters"));
    }
    if is_doc_language_placeholder(trimmed) {
        return Err(format!(
            "{field} cannot be placeholder value '{trimmed}'; pass an actual language (e.g., 中文 or English)"
        ));
    }
    crate::capture::validate_text_field(field, trimmed)?;
    Ok(trimmed.to_string())
}

pub(crate) fn extract_global_vault_language(root_files: &[crate::vault::RootDoc]) -> Option<String> {
    let agents = root_files.iter().find(|rf| rf.rel_path == "AGENTS.md")?;
    let mut fence: Option<(char, usize)> = None;
    let mut in_comment = false;
    let mut in_doc_lang_section = false;
    for line in &agents.lines {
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
        if let Some(open) = crate::bind::detect_fence_open(line) {
            fence = Some(open);
            continue;
        }
        // Ignore indented code blocks (4+ spaces or leading tab).
        let trimmed_spaces = line.trim_start_matches(' ');
        if line.len() - trimmed_spaces.len() > 3 || line.starts_with('\t') {
            continue;
        }
        let mut s = trimmed_spaces;
        if s.starts_with("<!--") {
            if let Some(end) = s.find("-->") {
                s = s[end + 3..].trim_start();
                if s.is_empty() {
                    continue;
                }
            } else {
                in_comment = true;
                continue;
            }
        }
        let heading = s.trim_end();
        if heading.eq_ignore_ascii_case("## Document Language") {
            in_doc_lang_section = true;
            continue;
        }
        if in_doc_lang_section && (heading.starts_with("# ") || heading.starts_with("## ")) {
            break;
        }
        if !in_doc_lang_section {
            continue;
        }
        if let Some(rest) = s.strip_prefix("- ").or_else(|| s.strip_prefix("* ")) {
            s = rest.trim_start();
        }
        let Some((raw_key, raw_val)) = s.split_once(':') else {
            continue;
        };
        let key = raw_key
            .trim()
            .trim_matches(|c| matches!(c, '*' | '`'))
            .trim();
        if !key.eq_ignore_ascii_case("global vault language") {
            continue;
        }
        let mut val = raw_val.trim();
        // Strip matching or wrapping markdown/quote delimiters around the value.
        loop {
            let next = val
                .trim()
                .trim_matches(|c| matches!(c, '`' | '*' | '"' | '\''))
                .trim();
            if next == val {
                break;
            }
            val = next;
        }
        if is_doc_language_placeholder(val) {
            return None;
        }
        if crate::capture::find_secret(val) || crate::config::contains_sensitive_env(val) {
            return None;
        }
        return Some(val.to_string());
    }
    None
}

pub(crate) fn run(args: &Args) -> Result<u8> {
    let raw_target = args.get("--target").ok_or("missing --target")?;
    let target_str = expand_path_vars(raw_target);
    let target = Path::new(&target_str);
    let allow_nonempty = args.flag("--allow-nonempty");
    let obsidian = args.flag("--obsidian");
    let lang = match args.get("--lang") {
        Some(raw) => Some(validate_doc_language("--lang", raw)?),
        None => None,
    };

    if target.exists() {
        if !target.is_dir() {
            return Err(format!("target '{}' exists and is not a directory", target.display()));
        }
        let is_nonempty = fs::read_dir(target)
            .map_err(|e| format!("failed to inspect '{}': {e}", target.display()))?
            .next()
            .is_some();
        if is_nonempty && !allow_nonempty {
            return Err(format!(
                "target directory '{}' is not empty (pass --allow-nonempty to merge without overwriting)",
                target.display()
            ));
        }
    } else {
        fs::create_dir_all(target)
            .map_err(|e| format!("failed to create '{}': {e}", target.display()))?;
    }

    for rel in ROLE_DIRS {
        let dir = target.join(rel);
        if let Ok(meta) = fs::symlink_metadata(&dir) {
            if meta.file_type().is_symlink() || !meta.is_dir() {
                return Err(format!("refusing to use unsafe directory path: {}", dir.display()));
            }
        } else {
            fs::create_dir_all(&dir)
                .map_err(|e| format!("failed to create '{}': {e}", dir.display()))?;
        }
    }

    let rendered_agents = DEFAULT_AGENTS_MD.replace(
        "__GLOBAL_DOC_LANGUAGE__",
        lang.as_deref().unwrap_or(UNCONFIGURED_GLOBAL_LANG),
    );
    let mut created = Vec::new();
    let mut skipped = Vec::new();
    for (rel, content) in [
        ("engram.toml", DEFAULT_ENGRAM_TOML),
        ("AGENTS.md", rendered_agents.as_str()),
        ("CLAUDE.md", "@AGENTS.md\n"),
        ("GEMINI.md", "@AGENTS.md\n"),
    ] {
        write_if_missing(target, rel, content, &mut created, &mut skipped)?;
    }

    if obsidian {
        let obs_dir = target.join(".obsidian");
        if let Ok(meta) = fs::symlink_metadata(&obs_dir) {
            if meta.file_type().is_symlink() || !meta.is_dir() {
                return Err(format!("refusing to write through unsafe '.obsidian' path: {}", obs_dir.display()));
            }
        } else {
            fs::create_dir_all(&obs_dir)
                .map_err(|e| format!("failed to create '{}': {e}", obs_dir.display()))?;
        }
        write_if_missing(target, ".obsidian/app.json", OBSIDIAN_APP_JSON, &mut created, &mut skipped)?;
    }

    println!("initialized vault: {}", target.display());
    if !created.is_empty() {
        println!("created: {}", created.join(", "));
    }
    if !skipped.is_empty() {
        println!("preserved existing: {}", skipped.join(", "));
    }
    if lang.is_none() {
        println!("next: confirm global vault document language with the user and record it in AGENTS.md (## Document Language) before writing global vault notes.");
    }
    println!("next: configure local vault & capability bindings in ~/.config/engram/config.toml (outside synced vault):");
    println!("  default_vault = \"my-vault\"  |  [vaults] my-vault = \"/path/to/vault\"");
    println!("  [capabilities.<cap-id>] probe = \"<read-only check>\"  # host-specific keys live here");
    Ok(0)
}

fn write_if_missing(
    root: &Path,
    rel: &str,
    content: &str,
    created: &mut Vec<String>,
    skipped: &mut Vec<String>,
) -> Result<()> {
    use std::io::Write;
    let dest = root.join(rel);
    match fs::OpenOptions::new().write(true).create_new(true).open(&dest) {
        Ok(mut f) => {
            f.write_all(content.as_bytes())
                .map_err(|e| format!("failed to write '{}': {e}", dest.display()))?;
            created.push(rel.to_string());
        }
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            skipped.push(rel.to_string());
        }
        Err(e) => return Err(format!("failed to create '{}': {e}", dest.display())),
    }
    Ok(())
}
