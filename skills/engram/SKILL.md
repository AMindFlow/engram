---
name: engram
description: Manage a local, Obsidian-compatible personal knowledge vault across AI coding harnesses (Codex, AGY, pi agent, dsh, etc.). Load deterministic context packs with local capability resolution and handoff receipts, capture human-readable observations with privacy gating and Obsidian cross-links, inspect inbox distillation clusters, create complete curated docs, bind repos passively, and check vault hygiene.
---

# `engram` — Cross-Harness Personal Memory & Capability Bridge

Treat any `engram` vault purely as an additional managed local directory (the user may keep it local-only or sync it across devices via Google Drive, iCloud, Syncthing, etc.). Never hardcode sync-provider assumptions or personal paths.

## 1. Core Workflow

0. **Document Language Agreement (check before first write)**:
   - **Global vault docs (first use after installing `engram`)**: Check `global_doc_language` in `engram context` output (or vault root `AGENTS.md` under `## Document Language`). If it is `TBD` / `UNCONFIGURED`, **ask the user in plain natural language** what language they want for their personal notes before writing any global note (`10-me/`, `20-env/`, `30-craft/`, global atoms), then record the agreed value on the `- **Global vault language**:` line in `<vault>/AGENTS.md` (keeping root `AGENTS.md` itself in English). When initializing a fresh vault after the user has already chosen a language, pass `engram init --target <dir> [--lang "<language>"]`.
   - **Per-project docs (before starting each new project)**: Always confirm the project's document language with the user before writing project docs/notes — **even when `global_doc_language` is already set** — (aligning repo docs / `managit --documentation-language` and vault `40-projects/<slug>/` + `repo:<id>` notes). **NEVER pass `--doc-lang` to `engram bind` based on `global_doc_language` alone**; only pass `--doc-lang` after the user explicitly confirmed that project's language in the current conversation.
   - **What stays portable**: Keep root `AGENTS.md` in English, keep YAML keys/enums, stable IDs (`proj-...`, `cap-...`, `obs-...`), and lowercase ASCII hyphenated filenames portable; write note prose (`summary`, headings, explanations, checklists, and examples) in the agreed language.

1. **Load context** at session start, repo/worktree switch, before `review`, and before `verify`/`cua`:
   ```sh
   engram context [--cwd <repo-path> | --project <slug|id>] --facets <ui,review,verify,cua,code,...> [--require <obs-id>] [--probe] [--strict-caps] [--format md|json]
   ```
   - Use `--project <slug|id>` for pure `type: infra` overlays (no code repo) or explicit manual selection; missing/ambiguous `--project` fails closed with exit `2`.
   - When no project matches `--cwd`, `cap:*` atoms belonging to capabilities configured on the current host are still loaded (when facets match), and `warnings` flags any active `cap:*` scope missing a `20-env/` card.
   - `engram context` strips standalone HTML comment scaffold prompts (`<!-- ... -->`) and counts section content + metadata chars in `used_chars`. Conflict detection covers all matched candidate atoms even when trimmed by `--budget` and focuses on real contradictions (authority tension or overlapping subject tokens/opposing polarity — unrelated `user-confirmed` rules in the same category are NOT flagged as conflicts).
   - If `--strict-caps` exits `4` (`UNRESOLVED_CAPABILITY` or `PROBE_FAILED`), **stop the dependent operation** (Fail-Closed). Pure-doc capabilities marked `requires_local: false` report `PORTABLE_ONLY` and do not fail `--strict-caps`.
   - If `--require` exits `3` (`MISSING_REQUIRED_RECORD`), **stop and report the missing record** instead of reviewing against stale context.
   - Ordinary prose Markdown links inside loaded notes are for human Obsidian discovery ONLY. Never auto-traverse them into agent context.

2. **Capture fresh observations** via `engram capture` (human-readable filenames + cross-links):
   ```sh
   engram capture \
     --category <feedback|taste|pitfall|env|decision> \
     --authority <user-confirmed|agent-inferred> \
     --scope <global|repo:<proj-id>|cap:<cap-id>> \
     --slug <short-ascii-kebab-slug> \
     --summary "<concise single-line rule <=160 chars>" \
     --facets <csv> \
     [--link <id[,id]>] \
     [--visual-ref <vault-rel-asset-path>] \
     [--source <host/harness>] \
     [--body-file <path> | --body "<structured Markdown: context, why, rules/steps, concrete example>"]
   ```
   - Filenames are human-readable (`YYYY-MM-DD-<category>-<slug>-<6char>.md`, auto-slugifying `--summary` if `--slug` is omitted), while `id:` stays `obs-YYYYMMDD-<6char>`.
   - Auto-links the active doc matching `repo:<id>` or `cap:<id>` plus any `--link <id[,id]>` targets under `## Related` using relative Markdown links.
   - `pitfall` and `decision` atoms emit a stderr warning if the body is empty or brief (`< 40` chars) — write real context, why, and concrete fix/example!
   - Pre-write gate rejects secrets, hardcoded user home paths, and `captures/` references before writing any file; warns on `<16x16 px` placeholder `visual_ref` images.
   - Prints `engram-ref: <id>` and `path: <vault-rel-path>`.

3. **Inspect inbox backlog & distillation targets**:
   ```sh
   engram inbox [--format text|json]
   ```
   - Shows curated note counts, active pending vs distilled atoms, undocumented capabilities missing `20-env/` cards, and `(scope, category)` clusters marked `[READY_TO_DISTILL]` (`>= 3` atoms) with concrete `next:` commands.

4. **Create complete curated notes** (NEVER leave hollow `<!-- ... -->` stubs):
   ```sh
   engram new <core|taste|capability|craft|note|draft|brief> <slug|domain/slug|proj/topic> \
     --summary "<text>" \
     [--facets <csv>] [--read-when <item[,item]>] \
     [--incorporates <obs-ids>] [--supersedes <ids>] \
     [--visual-ref <asset-path>] [--link <id[,id]>] \
     [--requires-local] \
     [--body-file <path> | --body "<complete Markdown content>"]
   ```
   - Pass `--body-file` (prefer single-quoted heredocs `<<'EOF'` so shells like `zsh` never expand Markdown backticks/`$`) or `--body` with real content right away so `engram check --strict` passes.
   - Use `--incorporates <obs-id[,obs-id]>` during distillation to suppress raw atoms deterministically even across out-of-order syncs.
   - **Exact filename mapping** (supports 2-level `<domain>/<topic>` splitting!): `core` -> `10-me/CORE.md`, `taste <slug|domain/slug>` -> `10-me/taste-<slug>.md` (or `10-me/<domain>/<topic>.md`), `capability <slug|domain/slug>` -> `20-env/<slug>.md` (or `20-env/<domain>/<topic>.md`), `craft <slug|domain/slug>` -> `30-craft/<slug>.md` (or `30-craft/<domain>/<topic>.md`), `note <proj>/<topic>` -> `40-projects/<proj>/<topic>.md`. Prefer `--link <id>` or read the printed `path:`.

5. **Merge incremental updates into an existing curated note** (lossless prose & metadata):
   ```sh
   engram merge <target-id> \
     [--summary "<text>"] [--facets <csv>] [--read-when <item[,item]>] \
     [--incorporates <obs-ids>] [--supersedes <ids>] [--link <id[,id]>] \
     [--append-file <path> | --append "<markdown>"]
   ```
   - Preserves all existing frontmatter and human prose verbatim, inserts appended Markdown right before a trailing `## Related` / `## Related Notes` / `## Related Reading` section, merges encoded cross-links cleanly, and refuses symlinks/inactive/unknown-key docs.

6. **Bind or update a repo/infra overlay passively** (NEVER writes inside the target repo):
   ```sh
   engram bind <slug> [--cwd <repo-path>] [--type repo|infra] [--cap <id[,id]>] [--apply <id[,id]>] [--constraint "<text>"] [--doc-lang "<language>"] [--notes "<text>" | --body-file <path>] [--update]
   ```
   - Automatically renders clickable relative Markdown links to `20-env/` capability cards and `10-me/`/`30-craft/` guidance inside a marked `<!-- engram:bindings:start/end -->` block.
   - Prefer `--update` when refreshing bindings or `match:` so existing frontmatter metadata and all custom prose outside the markers are preserved intact. Note: `--update --summary` updates frontmatter `summary:` only (custom prose lines below `# <slug>` remain untouched).

7. **Validate vault hygiene** and environment health:
   ```sh
   engram check --strict
   engram doctor [--probe] [--strict-caps]
   ```
   - `doctor` also reports `undocumented_capabilities` (missing `20-env/` cards) and `inbox_pending_atoms`. Note that `PROBE_OK` reflects only the exit code of the configured probe command — marker-file probes do not prove live binary or network readiness.

## 2. Human-First Obsidian Authoring Standard

Write every note for a **human opening Obsidian 3 months later**, not as a terse machine log line:
- **Context & Why**: Explain what broke or why the rule matters (e.g., cloud-sync half-writes corrupt CSVs; DPR=1 blurs CJK strokes on Retina).
- **Concrete Criteria / Commands / Examples**: Include real CSS rules, code snippets, test vectors, or numbered troubleshooting checklists (never raw multi-thousand-line log dumps).
- **Obsidian Graph Links**: Connect related notes with standard relative Markdown links (`[label](../path/file.md)`) or `--link <id>` so related concepts are clickable in Obsidian.
- **No Hollow Notes**: Never leave empty `# heading` docs or unfilled `<!-- ... -->` placeholders in curated folders.

## 3. Implicit Memory Signals & Smart Curated-Note Governance

Humans rarely say "capture an atom" or "run a distillation pass" — recognize implicit signals naturally:
- When working in an **unbound repo** (`matched_project: none`), proactively create a passive overlay with `engram bind <slug> --cwd <repo-path>`.
- When an active host capability or `cap:*` atom has **no `20-env/<cap>.md` card**, create one via `engram new capability ... --body-file ...` (keeping host-specific addresses/ports strictly in `~/.config/engram/config.toml`).
- When the user naturally asks to **"organize / tidy up notes for Obsidian"** OR when `engram inbox` flags clusters `[READY_TO_DISTILL]` (`>= 3` atoms), distill them into cohesive, cross-linked curated docs (`10-me/`, `20-env/`, `30-craft/`, `40-projects/`) with `incorporates: [<obs-ids>]` and update relevant `40-projects/<slug>/README.md` overlays via `bind --update --apply ... --cap ...`.
- **Distillation, minimal frontmatter & splitting discipline**:
  - **Path-first minimal frontmatter**: Do NOT duplicate in YAML what `path/filename` already encodes (`id`, `kind`, `category`, `created`, `updated`, default `scope: global`, `type: repo`, `status: active`, `requires_local: false`). Explicit keys stay supported as overrides when moving files or pinning IDs.
  - **Split-when-growing (low read-time)**: Keep `10-me/CORE.md` as a thin L0 index (`<= 120` lines). Keep each `10-me/` taste file focused on ONE topic (never lump visual palette + form errors + export naming + packaging into one giant doc). When `20-env/` or `30-craft/` grows, group by domain subdirs (`30-craft/sqlite/wal-backup.md`). When a project grows beyond a concise overview, split topic notes into `40-projects/<slug>/<topic>.md` (`engram new note <slug>/<topic> --facets ...`) so `context` loads only the relevant slice!
  - Keep global vault language and per-project language distinct (never generalize one project's language confirmation into "all future projects use X" in `10-me/CORE.md` unless the user explicitly asked for it).
  - **Revise obsolete clauses in place (never leave contradictions)**: When a user correction tightens or reverses an existing curated rule (e.g., removing a red-text exception), update/delete the stale clause in that curated note directly AND link `supersedes:` on atoms — appending a new paragraph alone leaves contradictory instructions live! Also clearly mark **user-confirmed preferences** vs **agent implementation suggestions** (exact hex codes, fonts, script idioms).
  - **Separate visual taste from situational architecture**: Never bundle packaging/storage defaults (e.g., single-file HTML, no modules, fixed port) inside a pure visual `taste` doc. Architecture follows the active project's requirements (e.g., multi-browser shared data needs a local service + separated data folder, not `localStorage`).
  - **Silent turn-end capture check**: Before wrapping up a substantive turn, silently check whether any user correction, data-loss prevention rule (e.g., backup/snapshot diff/confirm/undo, non-nested naming), concurrency fix (e.g., `409` optimistic locking + draft preservation), or reusable pitfall still lacks a durable note (`engram capture` / `30-craft/<domain>/<topic>.md` / `engram new note <proj>/<topic>`). Do NOT skip transferable design rationale just because the code exists in the repo!
  - **Keep replies concise & clean**: For everyday/non-technical users, default to **2–3 crisp sentences** (what changed, how to try it, key caveat). Avoid dumping walls of text or unnecessary absolute temp/experiment paths.
  - Always keep the core profile at `10-me/CORE.md` (`id: core`). After major distillation, run `engram context --cwd <unbound-dir> --facets <...>` to verify cross-project recall works (distilled rules appear in `sections`, not only in previews).
  - When a project-scoped atom is fully absorbed into `40-projects/<slug>/README.md` or a sub-note, record its `obs-...` ID in `incorporates:` (via `engram merge <id> --incorporates <obs-id>`) so `engram inbox` stays tidy.
- **Protection rule**: Never silently overwrite or delete existing human-edited curated notes in `10-me/`, `20-env/`, `30-craft/`, or `40-projects/` without user confirmation; create new notes or confirm before replacing human prose.

## 4. Silent Chat Etiquette (Zero-Plumbing Human Replies)

- **Silent by default on routine captures**: Do NOT append repetitive "I saved that to your notes" / "顺手记进笔记里了" meta-chatter after normal turns! Record silently and show memory through action. ONLY mention notes when: (a) confirming global/project document language, (b) the user explicitly asks to inspect/organize notes or asks whether you remembered something, or (c) surfacing a conflict needing user confirmation.
- **Match user communication register**: With everyday/non-technical users, lead with what changed and how to try it — avoid dumping internal QA mechanics ("headless browser", "code review", "race condition", "Retina capture") unless asked.
- When talking to a human developer who did NOT ask about `engram` internals, **NEVER** mention:
  - `engram` CLI commands or flags (`check --strict`, `inbox`, `doctor`, `context`, `bind`, `merge`, `capture`, `new`)
  - Context receipt metrics or internal states (`budget`, `conflicts=0`, `omitted_by_budget`, `missing_required`, `matched_project`, `RESOLVED_UNPROBED`, `distilled/suppressed`, `pending atoms`, `UNCONFIGURED`, `doc_language`)
  - Soft internal phrasing (`frontmatter`, `read trigger`, `"27 Markdown files (24 managed)"`, `AGENTS.md` when asking about note language)
  - Raw `obs-...` / `engram-ref:` IDs or "Vault Observations Recorded" footers
- Ask about global/project document language naturally in everyday words (e.g., *"Do you prefer your personal notes and this project's docs written in Chinese or English?"*).
- Reserve `engram-ref:` IDs and receipts strictly for explicit cross-harness handoff blocks or when the user asks about the vault.

## 5. What Must Be Recorded (Mandatory Triggers)

| Trigger | Category | Minimum Required Content |
| --- | --- | --- |
| Verified bug / tool / platform quirk | `pitfall` | **Symptom -> Diagnostic order -> Root cause -> Verified fix + concrete example** |
| Reusable debugging session | `pitfall` or `craft` | **Ordered elimination steps** that cut future triage time (no raw log dumps) |
| User behavior correction | `feedback` | Trigger context + explicit do/don't rule + rationale |
| Aesthetic / engineering preference | `taste` | Concrete verifiable criterion (e.g., `box-shadow blur <= 4px`), attach real screenshot (`>=16x16 px`) when visual |
| Abstract environment / CUA / toolchain discovery | `env` | Non-secret operational quirk (keep local instance/container/port bindings in `~/.config/engram/config.toml`) |
| Cross-session rationale | `decision` | Why A was chosen over B + revisit trigger |

**Do NOT record**: repo-searchable facts (`rg` / `git log`), transient branch/commit status, unverified guesses, secrets, or hardcoded user home paths. Also keep real/personal developer names out of target repository mock fixtures and sample test data.

## 6. Three-Way Classification Rule & Frontmatter Cheat-Sheet

Keep **"code in the repo (`managit`), experience in the vault (`engram`)"**:
- **Cross-project personal taste & local host topology** -> Vault evergreen (`10-me/`, `20-env/`, `30-craft/`).
- **Accepted durable product requirements (including UI/UX non-functional specs)** -> Code repo (`docs/specs/`; `managit` forbids frontmatter on `docs/specs/{spike,official,superseded}/*.md`, whereas `engram` requires frontmatter on vault notes).
- **In-flight session-emergent observations** -> `engram capture` atom (`00-inbox/atoms/`), distilled later into evergreen docs via `incorporates:`.

| `kind` (inferred from path) | Minimal explicit frontmatter keys (overrides allowed) |
| --- | --- |
| `core` (`10-me/CORE.md`) | `summary` |
| `taste` / `capability` / `craft` (`<domain>/<topic>.md`) | `summary`, `facets` (or `read_when`); add `requires_local: true` on local capabilities |
| `project` (`40-projects/<slug>/README.md`) | `summary`, `doc_language` (add `type: infra` / `status` / `match` / `requires_cap` / `applies` / `constraints` only when non-default) |
| `note` (`40-projects/<slug>/<topic>.md`) | `summary`, `facets` (loaded only for that project when facets match) |
| `atom` (`00-inbox/atoms/YYYY-MM-DD-<cat>-<slug>-<6>.md`) | `summary`, `authority` (add `scope` only for `repo:*` / `cap:*`; `facets` recommended) |
| `draft` / `brief` (`50-workbench/{drafts,briefs}/YYYY-MM-DD-<slug>.md`) | `summary` |

## 7. Hard Boundaries

- Never scan, list, or read the vault's `captures` directory unless the user explicitly names a specific file.
- Never run `git init` at a vault root unless explicitly requested.
- Never treat `agent-inferred` notes as equal to `user-confirmed` decisions; surface conflicts explicitly.
- Never claim visual verification passed from static code review alone.
