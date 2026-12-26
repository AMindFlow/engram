---
name: engram
description: Manage a local, Obsidian-compatible personal knowledge vault across AI coding harnesses (Codex, AGY, pi agent, dsh, etc.). Load deterministic context packs with local capability resolution and handoff receipts, capture human-readable observations with privacy gating and Obsidian cross-links, inspect inbox distillation clusters, create complete curated docs, bind repos passively, and check vault hygiene.
---

# `engram` — Cross-Harness Personal Memory & Capability Bridge

Treat any `engram` vault as an additional managed local directory (local-only or synced via Google Drive, iCloud, Syncthing, etc.). `engram` stays completely independent of whatever conventions or governance tools a code repository uses. Never hardcode sync-provider assumptions or personal paths.

## 1. Decision Framework (Write Gate)

Apply these 5 checks before recording anything:

- Required by a new developer to modify the project correctly? -> **Repository**.
- Saves the owner repeating context across harnesses? -> **Vault**. Otherwise **skip**.
- Route by meaning: `10-me/` (cross-project personal/taste), `20-env/` (owner machine/infra/CUA topology), `30-craft/` (transferable cross-project craft/pitfalls), `40-projects/<slug>/` (owner's personal overlay for this repo).
- Use `scope: global` only if still applicable AND worth loading by default in an unrelated project.
- `user-confirmed` covers explicit user statements only. Agent implementation choices -> `agent-inferred` or skip.
- **Evidence-bounded writing & reading**: Never widen scope or constraint strength beyond the user's evidence ("can work offline" != "always offline"; "has Python 3" != "system Python 3 only"; one project's `connect-src 'none'` or no-`fetch` rule != a global or host constraint). Treat loaded memories as contextual evidence: the active project's explicit requirements always take precedence.

Keep **code & product specs in the repo, cross-harness personal experience in the vault**: repo docs follow that repository's own layout and conventions; keep vault-specific frontmatter strictly inside the vault. Never store secrets, hardcoded user home paths, transient git status, or personal developer names in mock fixtures.

## 2. Document Language Agreement (Check Before First Write)

- **Global vault docs (first use & all vault notes)**: If `global_doc_language` in `engram context` (or root `AGENTS.md` under `## Document Language`) is `TBD` / `UNCONFIGURED`, ask the user naturally before writing any global note, then update `- **Global vault language**:` in `<vault>/AGENTS.md` (keeping root `AGENTS.md` itself in English). `global_doc_language` governs ALL personal vault notes (including `40-projects/<slug>/` overlays and `bind`-generated headings). For fresh vaults with an already-chosen language, pass `engram init --target <dir> --lang "<language>"`.
- **Per-project repository docs (before each new project)**: Always confirm the language for **that project's repository documentation** with the user — even when `global_doc_language` is already set. **NEVER pass `--doc-lang` to `engram bind` from `global_doc_language` alone**; pass it only after explicit confirmation in the current conversation. Product UI language remains an independent product requirement.
- **What stays portable**: Keep root `AGENTS.md` in English, YAML keys/enums, stable IDs (`proj-...`, `cap-...`, `obs-...`), and lowercase ASCII hyphenated filenames portable.

## 3. Core Workflow

Run `engram <cmd> --help` for full flag details.

1. **Load context** at session start, repo/worktree switch, before `review`, and before `verify`/`cua`:
   ```sh
   engram context [--cwd <repo-path> | --project <slug|id>] --facets <ui,review,verify,cua,code,...> [--require <obs-id>] [--probe] [--strict-caps] [--format md|json]
   ```
   - Use `--project <slug|id>` for `type: infra` overlays or explicit selection (missing/ambiguous exits `2`).
   - Exit `3` (`MISSING_REQUIRED_RECORD`) or exit `4` with `--strict-caps` (`UNRESOLVED_CAPABILITY` / `PROBE_FAILED`): stop the dependent operation and report the gap. Pure-doc capabilities with `requires_local: false` report `PORTABLE_ONLY`.
   - `engram context` surfaces loaded evidence with `authority` and `created` dates (plus unloaded project sub-notes, capabilities, and craft under `Candidate Previews`). `summary:` lines and `Candidate Previews` are discovery pointers ONLY — read the full source note before applying any constraint (check scope, exceptions, and contradictions). Adjudicate conflicts directly from loaded evidence; `conflicts=0` / `check=0` / `inbox=0` verify structure only, not natural-language consistency.
   - Ordinary prose Markdown links inside loaded notes are for human Obsidian discovery ONLY — never auto-traverse them into agent context.

2. **Capture observation** (keep detail proportional to evidence — never pad short preferences, and include symptom/cause/fix for verified pitfalls):
   ```sh
   engram capture --category <feedback|taste|pitfall|env|decision> --authority <user-confirmed|agent-inferred> --scope <global|repo:<proj-id>|cap:<cap-id>> --summary "<single-line rule <=160 chars>" --facets <csv> [--slug <ascii-kebab>] [--link <id[,id]>] [--visual-ref <rel-path>] [--body-file <path> | --body "<markdown>"]
   ```
   - Always pass `--scope` intentionally; link related notes via `--link <id>` (pre-write gate rejects secrets, user home paths, and `captures/` references).

3. **Create or merge curated notes** (no hollow `<!-- ... -->` stubs; prefer single-quoted heredocs `<<'EOF'` for `--body-file`):
   ```sh
   engram new <core|taste|capability|craft|note|draft|brief> <slug|domain/slug|proj/topic> --summary "<text>" [--facets <csv>] [--read-when <items>] [--incorporates <obs-ids>] [--supersedes <ids>] [--link <id[,id]>] [--requires-local] [--body-file <path>]
   engram merge <target-id> [--summary "<text>"] [--facets <csv>] [--incorporates <obs-ids>] [--link <id[,id]>] [--append-file <path> | --append "<md>"]
   ```
   - Paths: `core` -> `10-me/CORE.md`, `taste` -> `10-me/taste-<slug>.md` or `10-me/<domain>/<topic>.md`, `capability` -> `20-env/...`, `craft` -> `30-craft/...`, `note <proj>/<topic>` -> `40-projects/<proj>/<topic>.md` (`--facets` required).
   - Keep `10-me/CORE.md` as a thin L0 index (`<= 120` lines). Never lump unrelated topics into one doc or bundle situational architecture (e.g., single-file HTML, fixed port) inside a pure visual `taste` doc.

4. **Bind or update a repo/infra overlay passively** (never writes inside the target repo):
   ```sh
   engram bind <slug> [--cwd <repo-path>] [--type repo|infra] [--cap <id[,id]>] [--apply <id[,id]>] [--constraint "<text>"] [--doc-lang "<language>"] [--notes "<text>" | --body-file <path>] [--update]
   ```
   - Prefer `--update` when refreshing bindings or `match:` to preserve custom prose outside the `<!-- engram:bindings:start/end -->` block. `bind` owns `# <slug>`, so start `--notes`/`--body-file` at `##` (no duplicate H1). Keep project overview owner-facing and current in place (goal, current outcomes, key decisions, open gaps — keep DB foreign keys, HTTP status codes, CSS details, RFC headers, and test-command lists in the repo). `--update --summary` updates frontmatter `summary:` and refreshes the matching default summary line right below `# <slug>` while preserving custom prose.

5. **Inspect backlog & validate**:
   ```sh
   engram inbox [--format text|json]
   engram check --strict
   engram doctor [--probe] [--strict-caps]
   ```

## 4. Revision, Distillation & Retirement Lifecycle

- **Scope-bound in-place revision (intent over authorship)**: *An explicit user correction authorizes minimal in-place revision of the superseded statements within the same scope (same topic, same scope, clearly superseding the old rule). Preserve unrelated text and human annotations. Ask before ambiguous or broader changes.* Whenever creating or editing a note, verify `summary:` matches the body's semantic polarity, qualifiers, and current stage.
- **Two upkeep triggers**:
  1. When the user explicitly corrects a loaded curated rule, revise the superseded clause in place immediately — don't just append a contradictory atom.
  2. At natural task wrap-up, when new memories were added or the context receipt shows `inbox_pending > 0`, silently run `engram inbox` and triage only items with clear evidence (update/split a focused topic doc with `incorporates:`, set `status: archived`, or keep observing). Do not force pending to zero and never dump heterogeneous atoms into `10-me/CORE.md`.
- **Retirement (`status: archived`)**: Edit YAML frontmatter directly to set `status: archived` on obsolete or repo-only atoms (no delete by default; `context` skips archived docs, `inbox` omits them from pending, `check` keeps validating structure/links).
- **Onboarding triggers**: Bind unbound repos passively with `engram bind`, and scaffold missing `20-env/<cap>.md` cards when active capabilities lack docs. After binding a new project, if you want direct top-level navigation in Obsidian, optionally add a relative link under `10-me/CORE.md`'s project index. Keep real cross-project rules out of `40-projects/<slug>/`, and never generalize one project's language confirmation into a global default unless asked.

## 5. Human-First Obsidian Standard & Frontmatter Cheat-Sheet

Write for a human opening Obsidian 3 months later: keep prose concise, accurate, and proportional to its evidence (never pad preferences or host facts with fabricated commands, pixel/CSS checklists, or single-project security bans; reserve troubleshooting checklists/examples for verified `30-craft/` lessons where actually earned). Connect notes with relative Markdown links (`[label](../path/file.md)` or `--link <id>`). Keep frontmatter minimal (omit `id`, `kind`, `category`, `created`, `updated`, and default `scope: global`/`type: repo`/`status: active`/`requires_local: false`; explicit keys remain valid overrides):

| `kind` (inferred from path) | Minimal explicit frontmatter keys |
| --- | --- |
| `core` (`10-me/CORE.md`) | `summary` |
| `taste` / `capability` / `craft` (`<domain>/<topic>.md`) | `summary`, `facets` (or `read_when`); add `requires_local: true` for local capabilities |
| `project` (`40-projects/<slug>/README.md`) | `summary`, `doc_language` (add non-default `type`, `status`, `match`, `requires_cap`, `applies`, `constraints`) |
| `note` (`40-projects/<slug>/<topic>.md`) | `summary`, `facets` (loaded on facet match; otherwise previewed with facets) |
| `atom` (`00-inbox/atoms/YYYY-MM-DD-<cat>-<slug>-<6>.md`) | `summary`, `authority` (add `scope` for `repo:*`/`cap:*`; `facets` recommended; `status: archived` to retire) |
| `draft` / `brief` (`50-workbench/{drafts,briefs}/YYYY-MM-DD-<slug>.md`) | `summary` |

## 6. Silent Chat Etiquette (Zero-Plumbing Replies)

- **Silent by default**: Do NOT append "I saved that to your notes" / "顺手记进笔记里了" chatter after routine turns. Only mention notes when confirming global/project document language, asking about an ambiguous conflict, or answering direct questions about notes.
- **Match user register & stay concise**: For everyday/non-technical users, default to **2–3 crisp sentences** (what changed, how to try it, key caveat). Do not repeat full start/stop commands or long paths on every follow-up turn after the first unless they changed. Avoid internal QA mechanics unless asked.
- **Never leak internals** when the user didn't ask about the vault: no `engram` subcommands/flags, no receipt fields (`budget`, `conflicts`, `inbox_pending`, `omitted_by_budget`, `missing_required`, `matched_project`, `RESOLVED_UNPROBED`, `UNCONFIGURED`, `doc_language`, pending/suppressed counts), no soft jargon (`frontmatter`, `read trigger`, `"N Markdown files"`, `AGENTS.md` during language questions), and no raw `obs-...` / `engram-ref:` IDs.

## 7. Hard Boundaries

- Never scan, list, or read the vault's captures directory (default `00-inbox/captures/`, or `roles.captures` in `engram.toml`) unless the user explicitly names a specific file.
- Never run `git init` at a vault root unless explicitly requested.
- Never treat `agent-inferred` notes as equal to `user-confirmed` decisions; surface ambiguity explicitly.
- Never claim visual verification passed from static code review alone.
