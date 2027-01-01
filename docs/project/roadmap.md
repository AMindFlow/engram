---
summary: 承载 engram 从 v0.1.0 发布到 v0.1.x+ 真实使用观察期的阶段路线图与明确非目标。
read_when:
  - 确认 engram 当前所处里程碑阶段、验收退出条件或 Phase 切换时机
  - 评估 v0.1.x+ 新特性是否符合真实痛点触发门槛
---

# 项目路线图（Roadmap）

> 长期定位、范围边界与技术基线以 [项目概述](overview.md) 为单一事实来源；本文记录 `engram` 已确认的发布阶段与 `0.1.x+` 自治观察条件。

## 愿景与最终目标

- 让用户可在 Codex、AGY、Claude Code、pi agent、dsh 等多个 AI Coding Harness 间共享同一套人类可读、可被 Obsidian 浏览编辑、与代码仓及同步方式完全解耦的个人知识库，并通过单个零运行时静态 Rust CLI 提供确定性门禁与按需上下文装配。

## 阶段进度表

| 阶段 | 阶段目标与关键交付物 | 验收退出条件 | 关联需求 / 规格 | 状态 |
| --- | --- | --- | --- | --- |
| Phase 1（`v0.1.0`） | 核心静态 Rust CLI（10 子命令）、伴生 `SKILL.md`、9 角色目录、规范槽位、混合 L0/L1 + `read_when` + 条目在前 `INDEX.md`、全局提升边界、安装/Obsidian 文档、MIT LICENSE 与 GitHub Release，并在 Google Drive 知识库完成自举 | `cargo test --offline` 45/45 通过、Series A/B/C 与三路反事实回放达标、主理人签收 `0.1.0`、PR 合入 `main` 并发布 Release、`engram doctor --probe --strict-caps` 在真实库退出 0 | `REQ-01`–`REQ-06`、[Vault Schema](../specs/official/vault-schema.md)、[CLI Protocol](../specs/official/cli-protocol.md) | 已完成 |
| Phase 2（`v0.1.x+` 观察与按需演进） | 投入日常真实开发 1–3 个月形成自治；仅在真实痛点出现（例如笔记 >40 篇）时按需评估：L1 分组截断与轻量 `engram search`、易变条目的可选 `verified_at` 过期提醒、可选宿主生命周期钩子（`SessionEnd`/`PreCompact`）、移动端与 Obsidian **Bases** 属性体验优化 | 每一项新增能力须有真实日常摩擦证据，不引入反模式与冗余抽象 | [REQ-07 技能发现与项目记录](../specs/official/skill-routing.md)、[Obsidian 使用与配置建议](obsidian-setup.md) §4 | 观察中 |

## 当前聚焦阶段

- **当前状态** `v0.1.0` 已发布，进入 1–3 个月的日常使用观察期。`v0.1.1` 针对编码会话漏触发和记录范围改进伴生技能。
- **明确非目标**：常驻后台 daemon、后台自动 Dreaming 改写全局记忆、向量数据库或专有存储、强制所有事实经过 `atoms` 凑数、按时间自动删除记忆或自动晋升全局偏好、强绑 Obsidian 社区插件。
- **阶段同步**：阶段切换后同步更新 [当前状态](current-state.md) 与 [需求总览](../requirements/overview.md)。
