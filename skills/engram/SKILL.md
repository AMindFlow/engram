---
name: engram
description: Manage a local, Obsidian-compatible personal knowledge vault across AI coding harnesses (Codex, AGY, pi agent, dsh, etc.). Load deterministic context packs with local capability resolution and handoff receipts, capture collision-free observations with privacy gating, bind repos passively, and check vault hygiene.
---

# `engram` — Cross-Harness Personal Memory & Capability Bridge

Treat any `engram` vault purely as an additional managed local directory (the user may keep it local-only or sync it across devices via Google Drive, iCloud, Syncthing, etc.). Never hardcode sync-provider assumptions or personal paths.

## 1. Core Workflow

1. **Load context** at session start, repo/worktree switch, before `review`, and before `verify`/`cua`:
   ```sh
   engram context --cwd <repo-path> --facets <ui,review,verify,cua,code,...> [--require <obs-id>] [--probe] [--strict-caps] [--format md|json]
   ```
   - Inspect the **Context Receipt** first: `matched_project`, `constraints`, `capabilities`, `conflicts`, `omitted_by_budget`, `missing_required`, and `warnings`.
   - If `--strict-caps` exits `4` (`UNRESOLVED_CAPABILITY` or `PROBE_FAILED`), **stop the dependent operation** (Fail-Closed). Never guess another host, app instance, or container.
   - If `--require` exits `3` (`MISSING_REQUIRED_RECORD`), **stop and report the missing record** instead of reviewing against stale context.
   - Ordinary prose Markdown links inside loaded notes are for human Obsidian discovery ONLY. Never auto-traverse them into agent context.

2. **Capture fresh observations** when the user corrects behavior, confirms a reusable preference/taste, or a verified non-obvious pitfall is discovered:
   ```sh
   engram capture \
     --category <feedback|taste|pitfall|env|decision> \
     --authority <user-confirmed|agent-inferred> \
     --scope <global|repo:<proj-id>|cap:<cap-id>> \
     --summary "<concise single-line rule <=160 chars>" \
     --facets <csv> \
     [--visual-ref <vault-rel-asset-path>] \
     [--source <host/harness>] \
     [--body "<1-5 lines of context/evidence>"]
   ```
   - Outputs `engram-ref: <id>` and `path: <vault-rel-path>`.
   - Pass `engram-ref: <id>` in your handoff summary so the next harness can verify receipt via `--require <id>`.
   - Pre-write gate rejects secrets and hardcoded user home paths before writing any file.

3. **Bind a repo passively** (NEVER writes inside the target repo):
   ```sh
   engram bind <slug> --cwd <repo-path> [--type repo|infra] [--cap <cap-id>] [--apply <id>] [--constraint "<text>"]
   ```

4. **Validate vault hygiene** and environment health:
   ```sh
   engram check --strict
   engram doctor [--probe]
   ```

## 2. Three-Way Classification Rule (Repo vs Vault vs In-Flight Atom)

Keep **"code in the repo (`managit`), experience in the vault (`engram`)"**:

1. **Cross-project personal taste & local host topology** -> **Vault evergreen** (`10-me/`, `20-env/`, `30-craft/`).
   - Never commit machine-private host instances, local Docker names, or credentials into code repos OR synced vaults. Put local bindings in `~/.config/engram/config.toml`.
2. **Accepted durable product requirements (including non-functional UI/UX specs)** -> **Code repo** (`docs/specs/`).
   - Once an aesthetic or layout preference is confirmed as a requirement for a specific product, write it into the repo so collaborators without `engram` inherit it cleanly.
3. **In-flight session-emergent observations** -> **`engram capture` atom** (`00-inbox/atoms/`).
   - Immediately readable on the next `engram context` call before distillation. During compaction/distillation, record `incorporates: [<obs-id>, ...]` in the target evergreen note so readers deterministically suppress the atom even across out-of-order syncs.

## 3. Hard Boundaries

- Never scan, list, or read the vault's `captures` directory unless the user explicitly names a specific file.
- Never run `git init` at a vault root unless explicitly requested.
- Never treat `agent-inferred` notes as equal to `user-confirmed` decisions; surface conflicts explicitly.
- Never claim visual verification passed from static code review alone.
