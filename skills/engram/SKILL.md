---
name: engram
description: Use at the start of software project work, even when the user never mentions memory. Load local project decisions and preferences before creating a project, changing code, fixing a bug, testing, reviewing, packaging, deploying or handing off. At wrap-up retain only durable personal context in the Obsidian-compatible vault. Also use for explicit engram tasks. Skip unrelated chat and tasks that forbid external context.
---

# engram

Use the owner's local Markdown vault across coding tools. Keep it independent of the repository, its governance tools and its sync provider. Do not add engram dependencies or startup instructions to the user's project.

## Start with the current project

Honor tool and privacy limits first. For isolation, repo-only access, unrelated chat or an opt-out, skip personal context entirely. Read-only work permits reads only. Never write where the task forbids it. In delegated work follow the brief, reuse inherited context and leave routine writes to the lead.

1. Once the target directory is known, before planning, changes, review, verification or delivery, run this **once per project per session** from its root (or pass the actual target directory). Reuse an already loaded current result. Reload on a project switch or to verify a changed binding.
   ```sh
   engram context --cwd "$PWD"
   ```
   For an explicit project use `--project <slug|id>` instead of `--cwd`. Optional flags include `--facets <csv>`, `--require <id>` and `--format json`. Only use `--probe` for an authorized live check.
   - If the CLI or vault is unavailable or you see exit 2 (usage, config or project selection), correct obvious invocation errors only. Never guess paths, initialize a vault or change permissions to work around a failure. Continue independent work.
   - On exit 3 (missing required record) or 4 (capability failure with `--strict-caps`), stop the dependent step and report the gap. `PORTABLE_ONLY` needs no local binding.
2. Check the matched project and languages. The receipt already includes core, matched project entry, constraints, required capabilities and local bindings, bounded pending observations and explicit requirements. For an ambiguous match, resolve the project before applying or writing project facts. Omitted items are unknown. Only re-open loaded files to edit or verify a change.
3. **Available to Read** lists metadata only. Scan even on a new project. Open just the files whose `read_when` matches, resolving relative paths from the returned vault root. Never browse vault directories, inspect `engram.toml` or follow prose links recursively.
4. Apply relevant context to the actual deliverable. Current instructions take priority. A temporary override leaves the standing rule intact. Check consequential environment assumptions. A tool being installed does not mandate its use. Apply a prior fix only where its preconditions hold.

## Decide what survives

At a correction, handoff or completion, compare new evidence with what was loaded. **What would the owner have to explain again in a fresh session?** Keep just that difference, once, where it belongs. Record a confirmed decision directly once its scope and language are clear. Skip writes if nothing qualifies.

- Keep developer-facing requirements and facts recoverable from the checkout in the repository. Omit implementation details, example inputs, routine progress and test commands/results. Do not turn today's constraints or the agent's choices into standing preferences.
- Keep owner-specific priorities, rationale, future defaults, rejected options, local verification habits and dated gaps under `40-projects/<slug>/`. Usually one short paragraph in the project entry suffices. Keep the choice, rationale and conditions. Mark deferred work as such. Skip routine status sections. Split out `decisions.md`, `verification.md` or another topic only if independently useful. For durable handoffs point to repository evidence. Qualify assurance claims inline with date, scope, limits and evidence.
- Preserve **who, when and how often**. A request for this delivery does not create a policy for later deliveries. If the owner identifies an unresolved acceptance gap, keep only the dated gap and its scope. One person's untested experience says nothing about others. Distinguish scripted checks, agent inspection and owner testing. Never claim visual verification from source alone.
- Keep genuinely cross-project preferences in `10-me/`, stable portable machine facts in `20-env/`, and transferable debugging lessons in `30-craft/`. Record a lesson only after a verified fix exposes a non-obvious mechanism useful elsewhere. Preserve trigger, mechanism, fix, verification and applicability limits. Avoid quotas and empty stubs.
- Keep single-project feedback in that project. Repetition can justify asking, never promoting a rule globally. Require explicit confirmation of cross-project applicability before promoting. Use global scope only if worth loading by default in an unrelated project. Only explicit owner statements are user-confirmed. Inferences cannot override them.

## Write the smallest useful change

- Confirm the **vault language** if unset (`TBD` / `UNCONFIGURED`) before writing. Record it in the Global vault language line under Document Language in the vault's English root `AGENTS.md`. It governs all personal notes including project entries.
- Confirm each new project's **repository documentation language** with the user. An explicit choice for that project suffices. Never infer it from vault or UI language. If missing, continue independent coding. When repository docs or a durable project note are needed, ask only which language the repository docs should use. Wait before writing either. Resume the pending decision on reply. No storage commentary. Skip onboarding for a one-off task with neither.
- **New project with a durable signal** — choose a stable lowercase ASCII slug and a short subject. Put defaults once in the body. Reserve `--constraint` for enduring project restrictions. For a short note pass literal Markdown directly, with a real line break (shell example with values supplied as variables).
  ```sh
  engram bind "$slug" --cwd "$PWD" --doc-lang "$repo_language" --summary "$subject" --notes "$markdown"
  ```
  Start the body with `##`. Omit repeated titles and links. For longer text use `--body-file <path>` instead, keeping scratch files outside the project. Never put secrets, private connection details or absolute home paths in any note.
- **Existing project** — use the returned path and ID. Edit just the relevant passage in place. Preserve unrelated human content.
  - For an explicit correction check active prose, matching topic notes and constraints. Correct the choice at its source. An existing frontmatter constraint and its generated bindings block must agree. If they already state the rule, keep only its rationale or exceptions in prose. Preserve the scope of unrelated rules.
  - `bind --update` recalculates repository matching from the checkout, unions constraints and binding IDs, preserves custom prose and appends supplied notes. Use it from the right checkout to add bindings or refresh a stale `--summary`. Neither it nor `merge --append` retracts a rule. Avoid `--force`.
- **Verify** the saved wording, scope and references. After a binding or correction, re-run `engram context --cwd "$PWD"` for the target and look for stale rules. Run `engram check --strict` after writes. Structural checks cannot detect contradictory prose.
- Whenever memories were added or `inbox_pending > 0`, silently run `engram inbox`. Triage only with clear evidence and write permission. No automatic promotion or deletion.

## Less frequent operations

Skip routine help and index calls. Consult `engram <command> --help` for unfamiliar options or errors. Keep YAML keys, stable IDs (`proj-…`, `cap-…`, `obs-…`) and lowercase ASCII hyphenated filenames portable. Use short subject labels in `summary` (prefer ≤80, maximum 100). Keep rules in the body. Give `taste`, `capability`, `craft` and `note` a `read_when` trigger and exclusions. Facets rank candidates without hiding others.

- Write confirmed facts directly with `engram new core --summary "<subject>" --body-file <path>` or `engram new <taste|capability|craft|note> <slug|domain/slug|project/topic> --summary "<subject>" --read-when "<when and exceptions>" --body-file <path>`. Keep `10-me/CORE.md` within 60 lines and 2,400 characters across `Identity & Role`, `Communication & Delivery`, and `Working Boundaries & Language`. No manual routing links. Put detailed preferences in `taste-*` or `habits-*` peers.
- For genuinely provisional observations or a handoff needing a receipt, use `engram capture --category <feedback|taste|pitfall|env|decision> --authority <user-confirmed|agent-inferred> --scope <global|repo:proj-id|cap:cap-id> --summary "<≤160 chars>" --body-file <path>`. Treat inferred hypotheses as provisional. Distill via `engram merge <target-id> --incorporates <obs-ids> --append-file <path>` or `new --incorporates`. Use `new --supersedes <ids>` for explicit supersession. Retire obsolete observations with `status: archived`.
- `new` also supports `draft` and `brief`. Bindings support `--type repo|infra`, `--cap <ids>`, `--apply <ids>` and repeated `--constraint`. Keep private bindings in `~/.config/engram/config.toml` outside the synced vault. `new`, `merge` and `bind` sync managed `INDEX.md` blocks. Use `engram index` for index drift and `engram doctor` for setup diagnostics.

## Boundaries

Never scan, list or read the captures directory (default `00-inbox/captures/` or `roles.captures`) unless the user explicitly names a specific file. Never initialize Git at the vault root without an explicit request. Keep routine recall and upkeep silent, including progress updates. Discuss storage only for direct questions or a blocker that affects the requested work. Clarify ambiguous conflicts. Never claim an unsaved decision was saved. Keep commands, receipt fields, internal IDs and metadata jargon out of routine replies.
