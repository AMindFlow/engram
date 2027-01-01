---
name: engram
description: Use at the start of software project work, even when the user never mentions memory. Load local project decisions and preferences before creating a project, changing code, fixing a bug, testing, reviewing, packaging, deploying or handing off. At wrap-up retain only durable personal context in the Obsidian-compatible vault. Also use for explicit engram tasks. Skip unrelated chat and tasks that forbid external context.
---

# engram

Use the owner's local Markdown vault across coding tools. Stay independent of repository governance and sync providers. Do not add engram dependencies or startup instructions to projects.

For machine setup only (installing, relinking or upgrading this skill), skip project recall. If Codex is a target, read [Codex setup](#codex-setup) before inspecting personal files. Run that check once, even for a skill-only install.

## Start with the current project

Honor tool and privacy limits first. For isolation, repo-only access, unrelated chat or an opt-out, skip personal context entirely. Respect read-only work even at wrap-up. In delegated work follow the brief, reuse inherited context and leave routine writes to the lead.

1. **Select the actual target.** Use the project's existing directory, even if launched from elsewhere. If the target does not exist, first create only the authorized directory or requested repository. A parent lookup never covers a child project. Set `project_dir` to that path (`$PWD` only when already there).
2. Before planning, coding, review, verification or delivery, load once per project per session. Reuse a current result. Reload on a project switch.
   ```sh
   engram context --cwd "$project_dir"
   ```
   For an explicit ID or pathless infrastructure use `engram context --project <slug|id>` instead. Remember the selector. Options include `--facets <csv>`, `--require <id>` and `--format json`. Use `--probe` only for authorized live checks.
   - If the CLI or vault is unavailable or you see exit 2 (usage, config or project selection), correct obvious invocation errors only. Never guess paths, initialize a vault or change permissions to work around a failure. Continue independent work.
   - On exit 3 (missing required record) or 4 (capability failure with `--strict-caps`), stop the dependent step and report the gap. `PORTABLE_ONLY` needs no local binding.
3. Check project identity and languages. A path rule may match a parent even inside a nested Git checkout. Resolve mismatches and ambiguity before using project facts or writing. Do not bind an independent project to its parent or create overlapping matches.
   The receipt already loads core, the project entry, constraints, required capabilities and local bindings, bounded pending observations and explicit requirements. Treat omissions as unknown. Reopen loaded files only to edit or verify changes.
4. **Available to Read** lists metadata only. Scan even on a new project. Open just the files whose `read_when` matches, resolving relative paths from the returned vault root. Never browse vault directories, inspect `engram.toml` or follow prose links recursively.
5. Apply relevant context to the deliverable. Current instructions take priority. A temporary override leaves the standing rule intact. Verify consequential environment assumptions. Availability alone does not mandate a tool. Apply prior fixes only where their preconditions hold.

## Decide what survives

At a correction, handoff or completion, compare new evidence with the loaded context. **What would the owner need to explain again in a fresh session?** Write the new decision once. Skip writes if nothing qualifies.

- Leave developer-facing requirements and reproducible facts in the repository. Omit implementation details, example inputs, routine progress and test commands/results. Do not turn today's constraints or the agent's choices into standing preferences.
- Keep owner-specific priorities, rationale, future defaults, rejected options, local verification habits and dated gaps under `40-projects/<slug>/`. One short paragraph in the project entry usually suffices. Preserve conditions and mark deferred work. Skip routine status sections. Split out `decisions.md`, `verification.md` or another topic only if independently useful. For durable handoffs point to repository evidence. Qualify assurance claims inline with date, scope, limits and evidence.
- Preserve **who, when and how often**. A request for this delivery does not create a policy for later deliveries. If the owner identifies an unresolved acceptance gap, keep only the dated gap and its scope. Preserve attribution. Distinguish scripted checks, agent inspection and owner testing. Never claim visual verification from source alone.
- Keep genuinely cross-project preferences in `10-me/`, stable portable machine facts in `20-env/`, and transferable debugging lessons in `30-craft/`. Record a lesson only after a verified fix exposes a non-obvious mechanism useful elsewhere. Preserve trigger, mechanism, fix, verification and applicability limits. Avoid quotas and empty stubs.
- Keep project feedback local. Repetition can justify asking. Promotion requires explicit cross-project confirmation. Use global scope only when worth loading by default in unrelated work. Only explicit owner statements are user-confirmed. Inferences cannot override them.

## Write the smallest useful change

- Confirm the **vault language** if unset (`TBD` / `UNCONFIGURED`) before writing. Record it in the Global vault language line under Document Language in the vault's English root `AGENTS.md`. It governs all personal notes including project entries.
- Use the user's explicit **repository documentation language** for this project. Never infer it from vault or UI language. If missing, continue independent work. When repository docs or a durable project note are needed, ask only which language repository docs should use. Wait before writing either. Resume on reply. No storage commentary. Skip onboarding for one-offs with neither.
- **New project with a durable signal** — choose a stable lowercase ASCII slug and a short subject. Keep feature-specific defaults in the body. Reserve `--constraint` for enduring project-wide restrictions. A constraint already generates a visible copy, so never repeat it in prose. For a short note pass Markdown with a real line break. Supply values for the shell variables below.
  ```sh
  engram bind "$slug" --cwd "$project_dir" --doc-lang "$repo_language" --summary "$subject" --notes "$markdown"
  ```
  Start with `##`. Omit repeated titles and links. For longer text use `--body-file <path>` instead, keeping scratch files outside the project. Never put secrets, private connection details or absolute home paths in any note.
- **Existing project** — use the returned path and ID. Edit just the relevant passage in place. Preserve unrelated human content.
  - For an explicit correction, check active prose, matching topic notes and constraints. Revise the decision at its source. An existing frontmatter constraint and its generated bindings block must agree. If they already state the rule, keep only its rationale or exceptions in prose. Preserve the scope of unrelated rules.
  - To change a subject use `engram merge <project-id> --summary "<subject>"`. Check for a stale display label in the body. Preserve the ID, slug, custom text and every existing `match` rule.
  - `bind --update` **rebuilds repository matches** from the checkout and can drop other paths. Use only for intended binding changes after checking existing rules. It unions constraints and binding IDs and appends notes. Neither it nor `merge --append` retracts a rule. Avoid `--force`.
- **Verify** the saved wording, scope and references. After a binding or correction, repeat the original context command with the same directory or explicit project selector. Confirm the expected project ID and absence of stale rules. Run `engram check --strict` after writes. Structural checks cannot detect contradictory prose.
- Whenever memories were added or `inbox_pending > 0`, silently run `engram inbox`. Triage only with clear evidence and write permission. No automatic promotion or deletion.

## Less frequent operations

Skip routine help and index calls. Consult `engram <command> --help` for unfamiliar options or errors. Keep YAML keys, stable IDs (`proj-…`, `cap-…`, `obs-…`) and lowercase ASCII hyphenated filenames portable. Use short subject labels in `summary` (prefer ≤80, maximum 100 for curated docs or 160 for observations). Keep rules in the body. Give `taste`, `capability`, `craft` and `note` a `read_when` trigger and exclusions. Facets rank candidates without hiding others.

- Write confirmed facts directly with `engram new core --summary "<subject>" --body-file <path>` or `engram new <taste|capability|craft|note> <slug|domain/slug|project/topic> --summary "<subject>" --read-when "<when and exceptions>" --body-file <path>`. Keep `10-me/CORE.md` within 60 lines and 2,400 characters across `Identity & Role`, `Communication & Delivery`, and `Working Boundaries & Language`. No manual routing links. Put detailed preferences in `taste-*` or `habits-*` peers.
- For genuinely provisional observations or a handoff needing a receipt, use `engram capture --category <feedback|taste|pitfall|env|decision> --authority <user-confirmed|agent-inferred> --scope <global|repo:proj-id|cap:cap-id> --summary "<≤160 chars>" --body-file <path>`. Treat inferred hypotheses as provisional. Distill via `engram merge <target-id> --incorporates <obs-ids> --append-file <path>` or `new --incorporates`. Use `new --supersedes <ids>` for explicit supersession. Retire obsolete observations with `status: archived`.
- `new` also supports `draft` and `brief`. Bindings support `--type repo|infra`, `--cap <ids>`, `--apply <ids>` and repeated `--constraint`. Keep private bindings in `~/.config/engram/config.toml` outside the synced vault. `new`, `merge` and `bind` sync managed `INDEX.md` blocks. Use `engram index` for index drift and `engram doctor` for setup diagnostics.

## Codex setup

Installation only. Some Codex sessions list a skill's name and path without its description. A working link does not prove automatic use.

- Install once, normally at `~/.agents/skills/engram` for the target user. Copy the entire `engram/` folder from an extracted package. For the primary install, symlink only to a retained source checkout. Reuse a matching install. Check existing files and links before upgrades to avoid nested copies or overwriting user content.
- **Read only**, if allowed. Use the target user's `CODEX_HOME` or, only if unset, `~/.codex`. Never inspect both locations. A nonblank `AGENTS.override.md` takes precedence over `AGENTS.md`. Check only relevant instructions and keep unrelated content private. Never create, append to or replace either file during setup.
- If the effective instructions already cover the same behavior in any language, skip the suggestion. If instructions are inaccessible, conflicting, incomplete or shadowed by an override, ask the owner to review them without proposing a second rule.
- If the rule is absent, including on a new machine, explain the discovery limitation once at handoff. Give the actual personal file path and this optional line for the owner to add manually, keeping existing text. Never repeat the reminder during routine work.

  ```md
  - For software project work, use the `engram` skill at the start and wrap-up unless personal context is disallowed.
  ```

## Boundaries

Never scan, list or read the captures directory (default `00-inbox/captures/` or `roles.captures`) unless the user explicitly names a specific file. Never initialize Git at the vault root without an explicit request. Keep routine recall and upkeep silent, including progress updates. Discuss storage only for direct questions or a blocker that affects the requested work. Clarify ambiguous conflicts. Never claim an unsaved decision was saved. Keep commands, receipt fields, internal IDs and metadata jargon out of routine replies.
