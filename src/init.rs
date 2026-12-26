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

This directory is a local personal knowledge vault managed by `engram`. Users may keep it local-only or sync it across devices via any sync tool; to every agent harness, it is simply an additional managed local directory. `engram` stays completely independent of whatever conventions or governance tools a code repository uses.

## Document Language

- **Global vault language**: __GLOBAL_DOC_LANGUAGE__
- **Per-project repository language**: Before starting each new project, confirm the language for **that project's repository documentation** with the user and record it via `engram bind <slug> --doc-lang "<language>"`. Product UI language remains an independent product requirement.
- **Audience split & portability**: `global_doc_language` governs ALL personal vault notes (including `40-projects/<slug>/` overlays and generated binding headings). Keep root `AGENTS.md` in English, keep YAML frontmatter keys/enums, stable IDs (`proj-...`, `cap-...`, `obs-...`), and lowercase ASCII hyphenated filenames portable.

## Decision Framework (Write Gate)

Apply these 5 checks before writing any note:
- Required by a new developer to modify the project correctly? -> **Repository**.
- Saves the owner repeating context across harnesses? -> **Vault**. Otherwise **skip**.
- Route by meaning: `10-me/` (cross-project personal/taste), `20-env/` (owner machine/infra/CUA topology), `30-craft/` (transferable craft/pitfalls), `40-projects/<slug>/` (owner's personal overlay for this repo).
- Use `scope: global` only if still applicable AND worth loading by default in an unrelated project.
- `user-confirmed` covers explicit user statements only. Agent choices -> `agent-inferred` or skip.
- **Evidence-bounded writing & reading**: Never widen a note's scope or constraint strength beyond the user's evidence ("can work offline" != "always offline"; "has Python 3" != "system Python 3 only"; one project's CSP/API ban != a host rule). Treat loaded memories as contextual evidence: the active project's explicit requirements always take precedence.
- **Read vs discovery**: `summary:` lines and `Candidate Previews` are for discovery ONLY — read the full source note before applying any constraint (verify scope, exceptions, and contradictions). When creating or revising a note, verify `summary:` matches the body's semantic direction, qualifiers, and current stage.
- **Receipt honesty**: `conflicts=0`, `check=0`, and `inbox=0` verify deterministic structure only — never treat them as proof of natural-language consistency.

## Hard Boundaries

- **No Git at vault root**: Do not run `git init` inside this directory unless explicitly asked.
- **Captures are private**: Never scan, list, or read `00-inbox/captures/` unless the user explicitly names a specific file.
- **No secrets or machine-private bindings in vault**: Store machine-specific local host/container bindings in `~/.config/engram/config.toml` (outside any synced vault).
- **Scope-bound revision & lifecycle**: An explicit user correction authorizes minimal in-place revision of the superseded statements within the same scope (same topic, same scope, clearly superseding the old rule). Preserve unrelated text and human annotations. Ask before ambiguous or broader changes. Retire obsolete or repo-only atoms with `status: archived` (keep links/history; never delete by default).
- **No recursive link traversal**: Ordinary Markdown links in note bodies are for human discovery ONLY. Never automatically traverse linked notes into agent context. Expand context only via explicit frontmatter bindings (`requires_cap`, `applies`, `visual_ref`) or matched `read_when` triggers.

## Primary CLI Workflow

- Load context: `engram context [--cwd <repo-path> | --project <slug|id>] --facets <ui,review,verify,cua,code,...> [--require <obs-id>] [--probe] [--strict-caps]`
- Capture / inbox / curated notes / bind / validate: `engram capture`, `engram inbox`, `engram new <core|taste|capability|craft|note|draft|brief>`, `engram merge <id>`, `engram bind <slug>`, `engram check --strict`, `engram doctor [--probe] [--strict-caps]` (see `--help` for flags).
- **Closed-loop upkeep**: When the user explicitly corrects a loaded rule, revise the superseded curated clause in place immediately. At natural task wrap-up, if new memories were added or the context receipt reports `inbox_pending > 0`, silently run `engram inbox` and triage only items with clear evidence (update/split a topic doc, set `status: archived`, or keep observing — never force pending to zero or dump heterogeneous items into `10-me/CORE.md`). Create passive repo overlays (`engram bind`) on first work in an unbound repo and scaffold missing `20-env/<cap>.md` cards when active capabilities lack docs.

## Human-First Obsidian Standard

Write every note for a human opening Obsidian 3 months later:
- Keep every note concise, accurate, and proportional to its evidence — never pad short preferences or host facts with fabricated commands, pixel/CSS checklists, or single-project security bans, and never mirror repository module catalogs or test-command lists into `40-projects/<slug>/`. Reserve troubleshooting checklists and before/after examples for verified `30-craft/` lessons where actually earned.
- Update project overview status in place for the owner/requester (goal, current outcomes, key decisions, open gaps); keep engineering implementation details (DB foreign keys, HTTP status codes, CSS rules, RFC headers, test command lists) in the code repository. In `engram bind --notes/--body-file`, omit `#` top-level headings (`bind` owns `# <slug>`).
- Link related notes via standard relative Markdown links (`[label](../path/file.md)`) or `--link <id>` so Obsidian Graph View stays connected.
- **Zero-plumbing & silent human replies**: Routine note updates are **silent by default** — NEVER append repetitive "I saved that to your notes" chatter after normal turns, and NEVER mention `engram` CLI subcommands, receipt fields (`budget`, `conflicts`, `inbox_pending`, `UNCONFIGURED`, `doc_language`), soft internal jargon (`frontmatter`, `read trigger`, `"N Markdown files"`), or raw `obs-...` / `engram-ref:` IDs. Match the user's register (for everyday/non-technical users, lead concisely in 2–3 sentences with what changed, how to try it, and any caveat; do not repeat full startup/shutdown paths on every follow-up turn unless they changed). Only mention notes when confirming global/project document language (never stamp `--doc-lang` without user confirmation), asking about an ambiguous conflict, or answering direct questions about notes.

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
        let raw_trimmed = raw_val.trim();
        if crate::capture::find_secret(raw_trimmed) || crate::config::contains_sensitive_env(raw_trimmed) {
            return None;
        }
        let mut val = raw_trimmed;
        // Strip matching or wrapping markdown/quote delimiters and trailing sentence punctuation.
        loop {
            let next = val
                .trim()
                .trim_matches(|c| matches!(c, '`' | '*' | '"' | '\''))
                .trim_end_matches(|c| matches!(c, '.' | '。' | ';' | '；' | ',' | '，'))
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
