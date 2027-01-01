---
summary: 汇总 engram 已确认需求登记、对应正式规格与用户指南映射。
read_when:
  - 新增、梳理、拆分或追溯 engram 需求与对应规格
  - 核对 v0.1.x 功能覆盖与规格文档归属
---

# 需求总览

> 具体契约与验收条件以 `docs/specs/official/` 下对应维度文档为准，阶段规划见 [项目路线图](../project/roadmap.md)，流程见 [SDD 流程](../workflow/sdd.md)。

## 需求登记表

| 需求编号 | 概要 | 所属阶段 | 状态 | GitHub Issue | 关联规格 / 文档 |
| --- | --- | --- | --- | --- | --- |
| `REQ-01` | 跨 Harness 共享、同步无关、与代码仓治理工具完全解耦的纯 Markdown 知识库 | Phase 1 (`v0.1.0`) | 已生效 | PR #1 | [Vault Schema](../specs/official/vault-schema.md) |
| `REQ-02` | 仅存于本机的非同步能力绑定、敏感键脱敏与 `--strict-caps` / `--require` Fail-Closed 退出码契约 | Phase 1 (`v0.1.0`) | 已生效 | PR #1 | [Vault Schema](../specs/official/vault-schema.md)、[CLI Protocol](../specs/official/cli-protocol.md) |
| `REQ-03` | Obsidian 友好（零插件相对 Markdown 链接、Quick Capture 私人隔离区、双链不触发递归读取、规范槽位无空占位） | Phase 1 (`v0.1.0`) | 已生效 | PR #1 | [Vault Schema](../specs/official/vault-schema.md)、[Obsidian 使用与配置建议](../project/obsidian-setup.md) |
| `REQ-04` | 路由级元数据（`summary <= 100`、必填 `read_when`）、条目在前 `INDEX.md` 与混合 L0/L1 渐进披露 | Phase 1 (`v0.1.0`) | 已生效 | PR #1 | [Vault Schema](../specs/official/vault-schema.md)、[CLI Protocol](../specs/official/cli-protocol.md) |
| `REQ-05` | 读者分层文档语言约定、直写与 `capture` 分流、选择性 `30-craft/` 门禁、全局提升边界与内联能力限制 | Phase 1 (`v0.1.0`) | 已生效 | PR #1 | [CLI Protocol](../specs/official/cli-protocol.md)、[SKILL.md](../../skills/engram/SKILL.md) |
| `REQ-06` | GitHub 获取后可由 AI Agent 根据文档完成安装、挂载、初始化与自检（含 Release 预编译包与源码安装） | Phase 1 (`v0.1.0`) | 已生效 | PR #1 | [README](../../README.md)、[安装与多机配置指南](../project/install-guide.md) |
| `REQ-07` | 日常编码会话发现技能、按需读取与选择性记录，Codex 安装时提醒检查个人触发规则 | Phase 2 (`v0.1.1`) | 已生效 | [#3](https://github.com/AMindFlow/engram/issues/3) | [技能发现与项目记录](../specs/official/skill-routing.md)、[安装指南](../project/install-guide.md) |

## 原始需求快照索引（`sources/`）

`docs/requirements/sources/` 用于保存不可变原始需求材料，默认不整目录读取，仅在命中索引条目时按需查阅。当前尚无已归档的外部快照文件。
