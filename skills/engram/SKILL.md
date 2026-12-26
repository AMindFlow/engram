---
name: engram
description: Manage a local, Obsidian-compatible personal knowledge vault across AI coding harnesses (Codex, AGY, pi agent, dsh, etc.). Load deterministic context packs with local capability resolution and handoff receipts, capture collision-free observations with privacy gating, scaffold curated notes with built-in templates, bind repos passively, and check vault hygiene.
---

# `engram` — Cross-Harness Personal Memory & Capability Bridge

Treat any `engram` vault purely as an additional managed local directory (the user may keep it local-only or sync it across devices via Google Drive, iCloud, Syncthing, etc.). Never hardcode sync-provider assumptions or personal paths.

## 1. Core Workflow

1. **Load context** at session start, repo/worktree switch, before `review`, and before `verify`/`cua`:
   ```sh
   engram context [--cwd <repo-path> | --project <slug|id>] --facets <ui,review,verify,cua,code,...> [--require <obs-id>] [--probe] [--strict-caps] [--format md|json]
   ```
   - Use `--project <slug|id>` for pure `type: infra` overlays (no code repo) or explicit manual selection; missing/ambiguous `--project` fails closed with exit `2`.
   - `engram context` strips HTML comment scaffold prompts (`<!-- ... -->`) and counts section content + metadata chars in `used_chars`. Conflict detection covers all matched candidate atoms even when trimmed by `--budget`, and `suppressed_records` lists exact suppressed IDs with reasons.
- Inspect the **Context Receipt** first: `vault`, `matched_project`, `constraints`, `suppressed_records`, `capabilities`, `conflicts`, `omitted_by_budget` (including `summary`), `missing_required`, and `warnings`.
   - Every loaded section includes its `summary` and structured metadata (`kind`/`category`/`scope`/`facets`/`source`/`created`) plus `visual_ref` dimensions/usability warnings when attached.
   - If `--strict-caps` exits `4` (`UNRESOLVED_CAPABILITY` or `PROBE_FAILED`), **stop the dependent operation** (Fail-Closed). Pure-doc capabilities marked `requires_local: false` report `PORTABLE_ONLY` and do not fail `--strict-caps`.
   - If `--require` exits `3` (`MISSING_REQUIRED_RECORD`), **stop and report the missing record** instead of reviewing against stale context.
   - Ordinary prose Markdown links inside loaded notes are for human Obsidian discovery ONLY. Never auto-traverse them into agent context.

2. **Capture fresh observations** via `engram capture`:
   ```sh
   engram capture \
     --category <feedback|taste|pitfall|env|decision> \
     --authority <user-confirmed|agent-inferred> \
     --scope <global|repo:<proj-id>|cap:<cap-id>> \
     --summary "<concise single-line rule <=160 chars>" \
     --facets <csv> \
     [--visual-ref <vault-rel-asset-path>] \
     [--source <host/harness>] \
     [--body "<1-5 lines: symptom, diagnostic path, root cause, verified fix>"]
   ```
   - Prints `engram-ref: <id>` and `path: <vault-rel-path>`. Share `engram-ref: <id>` on handoff so the next harness passes `--require <id>`.
   - Note: mark `--authority user-confirmed` ONLY when directly confirmed by the user; default to `agent-inferred` otherwise.
   - Pre-write gate rejects secrets, hardcoded user home paths, and `captures/` references before writing any file; emits a non-blocking stderr warning when `--visual-ref` is a tiny `<16x16 px` placeholder.

3. **Scaffold curated notes (built-in templates, zero vault template drift)**:
   ```sh
   engram new <core|taste|capability|craft|draft|brief> <slug> [--summary "<text>"] [--facets <csv>] [--read-when <item[,item]>] [--requires-local]
   ```

4. **Bind or update a repo/infra overlay passively** (NEVER writes inside the target repo):
   ```sh
   engram bind <slug> [--cwd <repo-path>] [--type repo|infra] [--cap <id[,id]>] [--apply <id[,id]>] [--constraint "<text>"] [--update]
   ```
   - Prefer `--update` when refreshing `match:` (e.g., after adding a Git remote) so existing `requires_cap`, `applies`, `constraints`, and body prose are preserved.

5. **Validate vault hygiene** and environment health:
   ```sh
   engram check --strict
   engram doctor [--probe] [--strict-caps]
   ```

## 2. What Must Be Recorded (Mandatory Triggers)

| Trigger | Category | Minimum Required Content |
| --- | --- | --- |
| Verified bug / tool / platform quirk | `pitfall` | **Symptom -> Root cause -> Verified fix** (never unverified guesses) |
| Reusable debugging session | `pitfall` or `craft` | **Diagnostic elimination order** that cuts future triage time (no raw log dumps) |
| User behavior correction | `feedback` | Trigger context + explicit do/don't rule |
| Aesthetic / engineering preference | `taste` | Concrete verifiable criterion (e.g., `box-shadow blur <= 4px`), attach real screenshot (`>=16x16 px`) when visual |
| Abstract environment / CUA / toolchain discovery | `env` | Non-secret operational quirk (keep local instance/container names in `~/.config/engram/config.toml`) |
| Cross-session rationale | `decision` | Why A was chosen over B so later sessions do not re-litigate it |

**Do NOT record**: repo-searchable facts (`rg` / `git log`), transient branch/commit status, unverified guesses, secrets, or hardcoded user home paths.

## 3. Three-Way Classification Rule & Frontmatter Cheat-Sheet

Keep **"code in the repo (`managit`), experience in the vault (`engram`)"**:
- **Cross-project personal taste & local host topology** -> Vault evergreen (`10-me/`, `20-env/`, `30-craft/`).
- **Accepted durable product requirements (including UI/UX non-functional specs)** -> Code repo (`docs/specs/`; note `managit` forbids frontmatter on `docs/specs/{spike,official,superseded}/*.md`, whereas `engram` requires frontmatter on vault notes). Keep accepted product UI rules in the repo promptly — Round 3 stranger audits showed that unpromoted visual rules left only in `engram` make `managit`-only collaborators unable to distinguish defects from intent.
- **In-flight session-emergent observations** -> `engram capture` atom (`00-inbox/atoms/`). During distillation, record `incorporates: [<obs-id>, ...]` in the target evergreen doc so readers deterministically suppress the atom even across out-of-order syncs.

| `kind` | Required frontmatter keys |
| --- | --- |
| `core` | `kind`, `summary` (`id` recommended) |
| `taste` / `craft` / `capability` | `kind`, `summary`, `read_when` (`id` required if referenced; `requires_local` bool on `capability`) |
| `project` | `id`, `kind`, `type` (`repo\|infra`), `status`, `summary` |
| `atom` | `id`, `kind`, `category`, `authority`, `scope`, `summary`, `created` |
| `draft` / `brief` | `kind`, `summary`, `created` |

## 4. Hard Boundaries

- Never scan, list, or read the vault's `captures` directory unless the user explicitly names a specific file.
- Never run `git init` at a vault root unless explicitly requested.
- Never treat `agent-inferred` notes as equal to `user-confirmed` decisions; surface conflicts explicitly.
- Never claim visual verification passed from static code review alone.
