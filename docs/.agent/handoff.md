---
summary: 保存 engram v0.1.0 发布基线与 0.1.x+ 自治观察期的跨会话交接状态。
read_when:
  - 新会话接手 engram 后续维护或 0.1.x+ 演进任务
  - 核对 v0.1.0 发布基线与验证入口
---

# 跨会话交接文档

> 维护规范见 [交接与续作规范](conventions/handoff.md)，新建分支交接文档可复制 [交接模板](../templates/handoff.md)。

## 基线信息

- **当前分支**：`main`（经 PR #1 自 `feat/engram-mvp` 合入）
- **关联工作提交**：`7257ad4`（发布版本 `v0.1.0`）
- **关联 Issue / PR / 规格**：PR #1 · [Vault Schema](../specs/official/vault-schema.md) · [CLI Protocol](../specs/official/cli-protocol.md)
- **Checkpoint 来源**：`v0.1.0` 正式发布收口
- **更新时间**：2026-12-28

## 即时接手

- **已完成进展**：
  - `engram 0.1.0` 已补齐 [README](../../README.md)、[LICENSE](../../LICENSE)、[CHANGELOG](../../CHANGELOG.md)、[安装与多机配置指南](../project/install-guide.md)、[Obsidian 使用与配置建议](../project/obsidian-setup.md)，同步 [项目概述](../project/overview.md)、[项目路线图](../project/roadmap.md)、[当前状态](../project/current-state.md)、[需求总览](../requirements/overview.md) 与 [架构图解 ELI5](../architecture-eli5.html)。
  - `cargo test --offline` 45/45 通过（0 警告），`cargo build --release --offline` 通过，`managit check` 32 文件（24 受管）0 错误 0 警告，`gpt-6-astra medium` 复审 `No P1/P2 issues found.`。
- **已确认决策**：
  - 根 [AGENTS.md](../../AGENTS.md) 保持英文，项目自有文档使用 `中文`。
  - 进入 1–3 个月日常真实使用观察期（笔记 >40 篇后再按真实痛点评估规模检索、`verified_at`、可选生命周期钩子与 Obsidian Bases）。
  - `v0.1.0` 经 PR #1 `--merge` 合入 `main` 并打 `v0.1.0` tag / GitHub Release。
- **下一步直接动作**：
  - 在日常真实开发中使用 `engram` 并按需通过 `engram doctor --probe --strict-caps` 与 `engram check --strict` 维持自治。
  - 若遇到规模检索、过期条目或跨宿主漏记痛点，先记录真实案例，再按 [项目路线图](../project/roadmap.md) 规划 `0.1.x+`。
- **待按需读取路径**：
  - [当前状态](../project/current-state.md)
  - [项目路线图](../project/roadmap.md)
  - [Vault Schema](../specs/official/vault-schema.md)
  - [CLI Protocol](../specs/official/cli-protocol.md)
- **验证入口**：
  - 测试与构建：`cargo test --offline`、`cargo build --release --offline`
  - 文档防漂移：`managit check`
  - 知识库自治检查：`engram doctor --probe --strict-caps`、`engram check --strict`

## 未决风险与阻塞

- 远端免费私有组织暂未启用 branch ruleset，合入依赖 PR 检查与人工确认。
- 预编译 Release 当前仅包含 macOS Apple Silicon (`aarch64-apple-darwin`)；其他平台从源码构建（需 Rust >= 1.85）。
