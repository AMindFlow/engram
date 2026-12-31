---
name: engram
description: Use at the start of software project work, even when the user never mentions memory. Load local project decisions and preferences before creating a project, changing code, fixing a bug, testing, reviewing, packaging, deploying or handing off. At wrap-up retain only durable personal context in the Obsidian-compatible vault. Also use for explicit engram tasks. Skip unrelated chat and tasks that forbid external context.
---

# `engram` — Cross-Harness Personal Memory & Capability Bridge

Treat any `engram` vault as an additional managed local directory (local-only or synced via Google Drive, iCloud, Syncthing, etc.). `engram` stays completely independent of whatever conventions or governance tools a code repository uses. Never hardcode sync-provider assumptions or personal paths.

## 1. Decision Framework (Write Gate)

Apply these 5 checks before recording anything:

- Required by a new developer to modify the project correctly? -> **Repository**.
- Saves the owner repeating context across harnesses? -> **Vault**. Otherwise **skip**.
- Route by meaning: `10-me/` (cross-project user & taste), `20-env/` (owner machine/toolchains/remote hosts/CUA), `30-craft/` (transferable cross-project pitfalls), `40-projects/<slug>/` (owner's personal overlay for this repo).
- Use `scope: global` only if still applicable AND worth loading by default in an unrelated project.
- `user-confirmed` covers explicit user statements only. Agent implementation choices -> `agent-inferred` or skip.
- **Global promotion boundary**: Keep single-project corrections inside `40-projects/<slug>/` by default. Never edit or promote a project-scoped complaint into global curated docs (`10-me/CORE.md`, `10-me/taste-*.md`, `10-me/habits-*.md`, `20-env/*`) without explicit owner confirmation of cross-project applicability. Repetition across projects may justify proposing a global preference; it never constitutes authorization to promote one.
- **Evidence-bounded writing & reading**: Never widen scope or constraint strength beyond the user's evidence ("can work offline" != "always offline"; "has Python 3" != "system Python 3 only"; one project's `connect-src 'none'` or no-`fetch` rule != a global or host constraint). Active project requirements always take precedence.

## 2. Canonical Structure & Optional First-Time Onboarding

Materialize slots ONLY when real evidence exists (never create hollow stub files):

- **`10-me/`**: `CORE.md` (3 sections: `Identity & Role`, `Communication & Delivery`, `Working Boundaries & Language`; `<= 60` lines / `2,400` chars; NO manual routing links) + extensible peers `taste-*.md`, `habits-*.md`.
- **`20-env/`**: `local-machine.md`, `toolchains.md`, `remote-hosts.md` + extensible peers `<capability>.md` (non-secret; keep private connection details in `~/.config/engram/config.toml`).
- **`30-craft/`**: `<topic>.md` or `<domain>/<topic>.md` for verified cross-project pitfalls and diagnostic paths.
- **`40-projects/<slug>/`**: thin `README.md` (owner motivation, priorities, recovery entrypoint, confirmed `doc_language`, bindings). Split `decisions.md` (owner trade-offs, rejected preferences, exceptions to global habits), `verification.md` (owner local QA/CUA workflow & dated unverified experiential gaps), or `<topic>.md` when independently worth retrieving — never pad when `README.md` suffices.
- **`INDEX.md` routing**: Root `INDEX.md` links the 4 domain indexes; each domain (and any multi-file project/subdir) keeps a CLI-owned `<!-- engram:index:start/end -->` block synced by `new`/`bind`/`merge` and `engram index`.
- **Optional onboarding**: On a fresh vault with real user context or safe observable environment facts, offer a brief natural setup question (confirming global vault language first) and record only confirmed facts.

## 3. Document Language Agreement (Check Before First Write)

- **Global vault docs (first use & all vault notes)**: If `global_doc_language` in `engram context` (or root `AGENTS.md` under `## Document Language`) is `TBD` / `UNCONFIGURED`, ask naturally before writing any global note, then update `- **Global vault language**:` in `<vault>/AGENTS.md` (root `AGENTS.md` stays English). `global_doc_language` governs ALL vault notes (including `40-projects/<slug>/` and generated headings).
- **Per-project repository docs (before each new project)**: Always confirm the language for **that project's repository documentation** with the user — even when `global_doc_language` is already set. **NEVER pass `--doc-lang` to `engram bind` from `global_doc_language` alone**. Product UI language remains independent.
- **Portable identifiers**: Keep root `AGENTS.md` in English, YAML keys/enums, stable IDs (`proj-...`, `cap-...`, `obs-...`), and lowercase ASCII hyphenated filenames portable.

## 4. Routing-Grade Metadata Contract

| Field | Contract |
| --- | --- |
| `filename` | Predictable subject noun (e.g., `local-machine.md`, never single-project state like `mac-offline.md`) |
| `summary` | Short subject label only (`<= 80` chars recommended, `<= 100` ceiling; NO executable rules) |
| `read_when` | **Required** on `taste`, `capability`, `craft`, `note` — imperative trigger(s) plus key exclusions |
| `facets` | Optional ranking signal (never hides a doc) |
| Body | Sole authoritative source of rules, exceptions, and provenance |

## 5. Core Workflow & Progressive Reading Discipline

1. **Load context once** at session start, repo switch, before `review`, or before `verify`/`cua`:
   ```sh
   engram context [--cwd <repo-path> | --project <slug|id>] [--facets <csv>] [--require <id>] [--probe] [--strict-caps] [--format md|json]
   ```
   - **Do NOT** read `engram.toml`, run `ls` across vault directories, or re-read files already shown in full (unless editing them).
   - **L0 already loaded**: `CORE.md`, matched project `README.md`, `constraints`, `requires_cap` docs + local bindings, bounded pending in-scope atoms (`<= 10` / `<= 30%` budget), and explicit `--require` docs.
   - **L1 `Available to Read` (Not Loaded)**: ranked by `bound` (`applies`) -> `project` -> `matched` -> `discoverable` -> `atom-overflow`, each showing `path`, `summary`, and `read_when`. **Before planning or implementing** (including brand-new projects), scan `Available to Read` and open ONLY matching docs via `read_file`.
   - **Reconcile before planning**: Compare recalled taste, environment facts, and craft lessons against the active task. Follow explicit task requirements over conflicting historical taste (without overwriting unrelated global taste), retain compatible preferences, verify consequential environment assumptions (e.g., existing Python availability does not mandate Python), and apply `30-craft/` lessons only where their preconditions hold (never misapply browser-only checks to native desktop or CLI apps).
   - Exit `3` (`MISSING_REQUIRED_RECORD`) or exit `4` with `--strict-caps`: stop the dependent step and report the gap. `requires_local: false` reports `PORTABLE_ONLY`.
   - Ordinary prose Markdown links inside note bodies are for human Obsidian discovery ONLY — never recursively auto-traverse them.

   **Write path routing (direct curated write vs staged capture)**:
   - **Direct curated write (`new` / `merge` / `bind`)**: When a signal is already high-certainty and clearly scoped (explicit user rule, stable machine fact, verified cross-project `30-craft/` fix passing §6's gate, or project overlay update), write or revise the curated note directly (respecting §1's global promotion boundary). Never route clear facts through `atoms` just to pad counts.
   - **Staged capture (`capture` -> `inbox` -> distill)**: Use `engram capture` for weak, provisional, or mid-task signals — tentative observations not yet worth a standalone note, cross-harness review handoffs needing an `engram-ref:` receipt, or `agent-inferred` hypotheses awaiting repetition or owner confirmation. Triage pending atoms at wrap-up via `engram inbox`.

2. **Capture observation**:
   ```sh
   engram capture --category <feedback|taste|pitfall|env|decision> --authority <user-confirmed|agent-inferred> --scope <global|repo:<proj-id>|cap:<cap-id>> --summary "<label <=160 chars>" [--facets <csv>] [--slug <ascii-kebab>] [--link <id[,id]>] [--visual-ref <rel-path>] [--body-file <path> | --body "<markdown>"]
   ```

3. **Create or merge curated notes** (`--read-when` required on `taste|capability|craft|note`; `--summary <= 100` chars; `INDEX.md` auto-synced):
   ```sh
   engram new core --summary "<subject label>" [--body-file <path>]
   engram new <taste|capability|craft|note|draft|brief> <slug|domain/slug|proj/topic> --summary "<subject label>" [--read-when "<when to open and exclusions>"] [--facets <csv>] [--incorporates <obs-ids>] [--supersedes <ids>] [--link <id[,id]>] [--requires-local] [--body-file <path>]
   engram merge <target-id> [--summary "<subject label>"] [--read-when "<trigger>"] [--facets <csv>] [--incorporates <obs-ids>] [--link <id[,id]>] [--append-file <path> | --append "<md>"]
   ```

4. **Bind or update a repo/infra overlay passively** (never writes inside the target repo; `INDEX.md` auto-synced):
   ```sh
   engram bind <slug> [--cwd <repo-path>] [--type repo|infra] [--cap <id[,id]>] [--apply <id[,id]>] [--constraint "<text>"] [--doc-lang "<language>"] [--summary "<label <=100 chars>"] [--notes "<text>" | --body-file <path>] [--update]
   ```
   - Prefer `--update` to preserve custom prose outside `<!-- engram:bindings:start/end -->`. Start `--notes`/`--body-file` at `##` (no duplicate H1). Do not repeat links already listed in the bindings block inside body prose. As project scope expands, refresh `summary` with `bind --update --summary` including key search nouns/aliases so `40-projects/INDEX.md` stays searchable. Keep overview owner-facing and current (goal, outcomes, decisions, dated open gaps — keep DB foreign keys, HTTP codes, CSS rules, RFC headers, test commands, one-off test counts, and fixture IDs in repo or QA records; distinguish scripted, simulated, agent-verified, and owner-tested results accurately). For claims of verification, independent review, compatibility, or lossless data preservation, cite traceable evidence and scope (plus date when freshness matters) and place key scope limits or lossy caveats inline beside the capability/assurance they qualify (not only in a bottom verification section).

5. **Maintain indexes, inspect inbox & validate**:
   ```sh
   engram index
   engram inbox [--format text|json]
   engram check --strict
   engram doctor [--probe] [--strict-caps]
   ```

## 6. Revision, Distillation & Retirement Lifecycle

- **Scope-bound in-place revision**: Explicit user correction authorizes minimal in-place revision of superseded clauses **within the same scope** (respecting §1's global promotion boundary; move conditional rules out of `CORE.md` into `10-me/<topic>.md` with `read_when` only when global scope is confirmed). Always verify `summary:` matches the body's subject and current stage.
- **Task wrap-up upkeep**: If new memories were added or `inbox_pending > 0`, silently run `engram inbox` and triage only items with clear evidence. After a verified fix or substantial rework (at wrap-up or before handoff), consider a `30-craft/` note ONLY when execution confirmed the solution, an unexpected failure exposed a non-trivial mechanism, and the lesson stays actionable in an unrelated project with trigger/mechanism/fix/verification preserved (otherwise skip silently — never enforce a quota). Preserve applicability boundaries whenever a fix could cause harm outside its original context (avoid unconditional global overrides), and distinguish reusable principles from clearly labeled illustrative examples (no rigid template). Retire obsolete or repo-only atoms with `status: archived` (no delete by default).
- **Receipt honesty**: `conflicts=0`, `check=0`, and `inbox=0` verify deterministic structure only, not natural-language consistency.

## 7. Silent Chat Etiquette & Hard Boundaries

- **Silent by default**: Do NOT append "I saved that to your notes" chatter after routine turns. Only mention notes when confirming global/project document language, asking about an ambiguous conflict, or answering direct questions about notes. Match user register concisely (2–3 sentences for non-technical users). Never leak `engram` subcommands, receipt fields, jargon (`frontmatter`, `read trigger`), or raw `obs-...` / `engram-ref:` IDs.
- Never scan, list, or read the vault's captures directory (default `00-inbox/captures/`, or `roles.captures` in `engram.toml`) unless the user explicitly names a specific file.
- Never run `git init` at a vault root unless explicitly requested.
- Never treat `agent-inferred` notes as equal to `user-confirmed` decisions; never claim visual verification passed from static code review alone.
