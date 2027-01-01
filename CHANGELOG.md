# Changelog

All notable changes to `engram` are documented in this file.

## [0.1.1] - 2027-01-02

- 调整技能描述和启动步骤，让编码、调试、评审与交付任务更容易在动手前加载目标项目的上下文。明确要求隔离时跳过个人上下文。
- 收尾时保留有长期价值的个人取舍，区分项目约定、一次性例外与长期纠偏，减少重复记录仓库已有的实现细节。
- 为 Codex 安装、重挂或升级技能时，安装 Agent 只读核对生效的个人指令。缺少约定时向用户提醒一次，已有等价规则时跳过，不代写个人文件。
- macOS Apple Silicon 预编译包包含更新后的技能，另提供独立技能 ZIP。CLI 命令、依赖和知识库格式保持兼容，无需迁移。

## [0.1.0] - 2026-12-28

First public-ready release consolidating the core CLI, portable Agent Skill, Obsidian-compatible vault protocol, and empirical validation across Series A/B/C (`0.0.1`–`0.0.18`).

### Added
- **Static zero-runtime Rust CLI (`engram`)** with 10 subcommands: `init`, `context`, `capture`, `inbox`, `new`, `merge`, `bind`, `index`, `check`, `doctor`, and deterministic exit codes (`0` / `1` / `2` / `3` / `4`).
- **9-role Obsidian-compatible Markdown vault** (`00-inbox/atoms`, `00-inbox/captures`, `10-me`, `20-env`, `30-craft`, `40-projects`, `50-workbench`, `90-archive`, `99-assets`), sync-agnostic and Git-free at root.
- **Canonical slots & extensible peers (no hollow stubs)** for `10-me/` (`CORE.md`, `taste-*.md`, `habits-*.md`), `20-env/` (`local-machine.md`, `toolchains.md`, `remote-hosts.md`, `<capability>.md`), `30-craft/`, and `40-projects/<slug>/` (`README.md` plus optional `decisions.md`, `verification.md`, `<topic>.md`).
- **Routing-grade metadata & hybrid L0/L1 context loading**: stable subject-noun filenames, short `summary` labels (`<=100` chars non-atom, `<=160` atoms), mandatory `read_when` triggers with exclusions on routable docs, optional `facets` as ranking signals, bounded in-scope L0 atoms (`<=10` / `<=30%` budget), and L1 `Available to Read` previews.
- **Entries-first per-directory `INDEX.md` routing**: auto-synced `<!-- engram:index:start/end -->` blocks positioned before slot/maintenance footers, localized sub-index link labels (`· [目录]` / `· [index]`), byte-preserving edits outside markers (including CRLF and trailing newlines), and safe upgrade/localization for untouched scaffolds.
- **Machine-local capability bindings & Fail-Closed probes**: `~/.config/engram/config.toml` stays outside synced vaults, redacts sensitive keys, distinguishes `PORTABLE_ONLY` from `UNRESOLVED_CAPABILITY`, and gates `--strict-caps` / `--require`.
- **Portable Agent Skill (`skills/engram/SKILL.md`)**: audience-split document language agreement, write-path routing (direct curated writes vs staged `capture` -> `inbox` -> distill), selective `30-craft/` extraction gate, reconcile-before-planning, normative global promotion boundary, and inline capability caveats.
- **Agent-ready installation & user guides**: root `README.md`, `LICENSE` (MIT), `docs/project/install-guide.md`, `docs/project/obsidian-setup.md`, synced official specs (`docs/specs/official/vault-schema.md`, `docs/specs/official/cli-protocol.md`), and offline `docs/architecture-eli5.html`.

### Changed / Hardened
- Removed pseudo-semantic conflict heuristics (retaining `conflicts: []` for JSON schema compatibility) so receipt honesty explicitly separates structural checks from semantic judgment.
- Pure relative Markdown links in `bind` and `--link` outputs prevent stale summary copies across notes.
- Write-time gates reject secrets, hardcoded home-directory paths, reserved `INDEX` basenames, unsafe symlinks, and out-of-bounds `visual_ref` paths; `engram init --obsidian` writes relative Markdown link settings.

### Validation
- `45/45` unit, CLI, parsing, boundary, and regression tests passing (`cargo test --offline`, 0 warnings).
- Series C (`0.0.14`–`0.0.18`, 13 sessions across 4 real projects plus 3-way counterfactual replay): `0/13` blind `engram.toml` reads, `0/13` `ls vault` sweeps, `0/13` redundant L0 re-reads, `17/17` relevant L1 docs opened, `3/3` irrelevant browser-only craft offers skipped, and `3/3` global promotion boundary replays passed.
