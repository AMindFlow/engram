---
name: engram
description: Use at the start of software project work, even when the user never mentions memory. Load local project decisions and preferences before creating a project, changing code, fixing a bug, testing, reviewing, packaging, deploying or handing off. At wrap-up retain only durable personal context in the Obsidian-compatible vault. Also use for explicit engram tasks. Skip unrelated chat and tasks that forbid external context.
---

# engram

Use the owner's local Markdown vault across coding tools. Keep it independent of the repository, its governance tools and its sync provider. Never add a dependency or startup instruction to the user's project.

## Start with the current project

Respect the task's tool, access and privacy boundaries. Skip personal context for isolated or repo-only work, unrelated chat, or when the user opts out. Read-only work allows permitted reads only. In delegated work follow the brief, reuse inherited context and leave routine writes to the lead.

1. Once the target directory is known, before planning, changes, review, verification or delivery, run this **once per project per session** from its root (or pass the actual target directory). Reuse an already loaded current result. Reload on a project switch or to verify a changed binding.
   ```sh
   engram context --cwd "$PWD"
   ```
   Optional flags: `--project <slug|id>` instead of `--cwd`, `--facets <csv>`, `--require <id>`, `--format json`. Use `--probe` only for an authorized live check. Exit 3 (missing required record) or 4 (strict capability failure with `--strict-caps`) blocks the dependent step. Report the gap. `PORTABLE_ONLY` needs no local binding. If the CLI or vault is unavailable, do not guess paths, initialize a vault or change permissions. Continue independent work.
2. Check the matched project and languages. The receipt already includes core, matched project entry, constraints, required capabilities and local bindings, bounded pending observations and explicit requirements. Respect omissions and ambiguity. Do not re-read loaded files except to edit them.
3. **Available to Read** lists metadata only. Scan even on a new project. Open just the files whose `read_when` matches, resolving relative paths from the returned vault root. Never browse vault directories, inspect `engram.toml` or follow prose links recursively.
4. Apply relevant context to the actual deliverable. Current instructions take priority. Check consequential environment assumptions. A tool being installed does not mandate its use. Apply a prior fix only where its preconditions hold.

## Decide what survives

At a correction, handoff or completion, compare new evidence with what was loaded. **What would the owner have to explain again in a fresh session?** If nothing changed, skip the write.

- Keep developer-facing requirements, implementation, tests, release logs and recovery details in the repository. One-off requests, sample data, counts and agent choices do not become preferences.
- Keep owner-specific priorities, rationale, future defaults, rejected options, local verification habits and dated gaps under `40-projects/<slug>/`. A thin `README.md` with the goal, decisions and a recovery pointer usually suffices. Split out `decisions.md`, `verification.md` or another topic only if independently useful. Distinguish requested, implemented, scripted, agent-verified and owner-tested outcomes. Put limits and traceable evidence beside assurance claims.
- Keep genuinely cross-project preferences in `10-me/`, stable portable machine facts in `20-env/`, and transferable debugging lessons in `30-craft/`. Record a lesson only after a verified fix exposes a non-obvious mechanism useful elsewhere. Preserve trigger, mechanism, fix, verification and applicability limits. Avoid quotas and empty stubs.
- Keep single-project feedback in that project. Repetition can justify asking, never promoting a rule globally. Require explicit confirmation of cross-project applicability before promoting. Use global scope only if worth loading by default elsewhere. Preserve qualifiers. Only explicit owner statements are user-confirmed.

## Write the smallest useful change

- Confirm the **vault language** if unset (`TBD` / `UNCONFIGURED`) before writing. Record it in the Global vault language line under Document Language in the vault's English root `AGENTS.md`. It governs all personal notes including project entries.
- Confirm each new project's **repository documentation language** with the user. An explicit choice for that project suffices. Never infer it from vault or UI language. If missing, ask naturally before writing repository documentation or binding the project. Do not block independent coding, create a placeholder or force onboarding for a one-off task.
- For an unbound project with durable owner context and a confirmed language, use a lowercase ASCII slug and a short subject. The CLI derives the match from the checkout. Keep changeable preferences once in the body. Reserve `--constraint` for enduring project constraints, without repeating them in prose.
  ```sh
  engram bind <slug> --cwd "$PWD" --doc-lang "<confirmed repo language>" --summary "<subject>" --body-file <path>
  ```
  For short text, use `--notes "<markdown>"` instead of `--body-file`. Start the body with `##`, omit duplicate headings and binding links. No machine-specific home paths, secrets or private connection details in notes.
- For an existing entry, use the returned ID and path. Revise an explicitly corrected clause in place within its scope. **Appending does not retract old decisions.** Check active constraints and prose together. `bind --update` preserves custom prose, unions constraints and bindings, and appends supplied notes. Use it to refresh bindings or summary as scope expands, never to replace a paragraph. Preserve unrelated human content. Avoid `--force`.
- After writes verify the actual text, scope and references. Run `engram check --strict`. After adding memories or if `inbox_pending > 0`, silently run `engram inbox`, triage only with clear evidence. No automatic promotion or deletion. Structural checks do not prove semantic consistency.

## Less frequent operations

Consult subcommand help when an option is unclear or rejected. Keep YAML keys, identifiers and lowercase hyphenated filenames portable. Use short subject labels in `summary` (prefer ≤80, maximum 100). Give `taste`, `capability`, `craft` and `note` a `read_when` trigger and exclusions. Facets rank candidates without hiding others.

- Write confirmed facts directly with `engram new core --summary "<subject>" --body-file <path>` or `engram new <taste|capability|craft|note> <slug|domain/slug|project/topic> --summary "<subject>" --read-when "<when and exceptions>" --body-file <path>`. Keep `10-me/CORE.md` within 60 lines and 2,400 characters, with identity and role, communication and delivery, working boundaries and language. No manual routing links. Put detailed preferences in `taste-*` or `habits-*` peers.
- For genuinely provisional observations or a handoff needing a receipt, use `engram capture --category <feedback|taste|pitfall|env|decision> --authority <user-confirmed|agent-inferred> --scope <global|repo:proj-id|cap:cap-id> --summary "<≤160 chars>" --body-file <path>`. Treat inferred hypotheses as provisional. Distill via `engram merge <target-id> --incorporates <obs-ids> --append-file <path>` or `new --incorporates`. Retire obsolete observations with `status: archived`.
- Bindings support `--type repo|infra`, `--cap <ids>`, `--apply <ids>` and repeated `--constraint`. Keep private bindings in `~/.config/engram/config.toml` outside the synced vault. `new`, `merge` and `bind` sync managed `INDEX.md` blocks. Use `engram index` for index drift and `engram doctor` for setup diagnostics.

## Boundaries

Never scan, list or read the captures directory (default `00-inbox/captures/` or `roles.captures`) unless the user explicitly names a specific file. Never initialize Git at the vault root without an explicit request. Keep routine recall and upkeep silent. Ask briefly about missing language choices or ambiguous conflicts. Answer direct questions about notes plainly. Keep commands, receipt fields, internal IDs and metadata jargon out of routine replies.
