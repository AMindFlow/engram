---
summary: 记录项目当前所处阶段、里程碑基线、长期验证入口与阶段性风险，日常续作指向 handoff。
read_when:
  - 了解项目当前所处阶段（Phase）、里程碑基线或阶段性风险
  - 查找当前项目已确认的构建、静态检查或测试命令入口
  - 阶段或里程碑切换后同步项目现状基线
---

# 当前状态

> 本文件采用缓更新策略，主要在阶段/里程碑切换、验证入口变更或阶段性风险调整时更新，不重复 [项目概述](overview.md) 中的长期信息。

## 基线状态

- **当前阶段**：完成 `engram 0.0.18`（Series C 四轮实机路由与读取实验 `0.0.14`–`0.0.18` 及三路反事实回放全部通过；并已按评审意见完成 `0.1.0` 前低成本收口：同步 `vault-schema.md` / `cli-protocol.md` / `overview.md` 至 `0.0.18` 现行行为、在 `SKILL.md` 明确直写与 `capture` 分流口径、新增 [Obsidian 使用与配置建议](obsidian-setup.md)；`0.1.0` 仍待主理人人工验收签收后发布）。
- **默认分支**：`main`（GitHub Flow；当前推进分支 `feat/engram-mvp`，远端 `AMindFlow/engram` 私有仓）。
- **合并策略**：`pr-update-and-merge`（私有免费组织暂不支持 repository ruleset）。

## 阶段焦点

- 保持 `0.0.18` 收官候选态，等待主理人人工验收并决定是否发布 `0.1.0`。
- 验证入口：`cargo test --offline`（45/45 通过）、`cargo build --release --offline`、`managit check`（本仓库自检）、`engram check --strict`、`engram index` 与 `engram doctor --strict-caps`。

## 未决决策与已知风险

- 远端免费私有组织暂未启用 branch ruleset，合入依赖 PR 检查与人工确认。
- 探针 `PROBE_OK` 反映用户配置命令的退出码，工具本身无法证明外部宿主机业务语义。

## 验证入口

- 单元与集成测试：`cargo test --offline`
- 释放构建：`cargo build --release --offline`
- 文档防漂移检查：`managit check`
- 个人知识库自检：`engram check --strict` 与 `engram doctor --strict-caps`

## 下一步建议阅读

- 长期架构地图：[项目概述](overview.md)
- 核心规格：[Vault Schema](../specs/official/vault-schema.md)、[CLI Protocol](../specs/official/cli-protocol.md)
- Obsidian 配置建议：[Obsidian 使用与配置建议](obsidian-setup.md)
