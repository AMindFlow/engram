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

- **当前阶段**：正式发布 **`engram 0.1.0`**（完成 Series A/B/C 共 10 轮实机实验与三路反事实回放、补齐 GitHub Agent 自助安装文档 `README.md`/`LICENSE`/`CHANGELOG.md`/`install-guide.md`、同步官方规格与 ELI5 图解，并将在本机 Google Drive `hive` 知识库完成自举，开启 `0.1.x+` 自治观察期）。
- **默认分支**：`main`（GitHub Flow，PR #1 合入 `main` 并打 `v0.1.0` tag 与 GitHub Release；远端 `AMindFlow/engram` 私有仓）。
- **合并策略**：`pr-update-and-merge`（私有免费组织暂不支持 repository ruleset）。

## 阶段焦点

- 保持 `0.1.0` 稳定自用 1–3 个月（笔记 > 40 篇），让真实使用摩擦驱动后续 `0.1.x+` 改进（参见 [项目路线图](roadmap.md)）。
- 验证入口：`cargo test --offline`（45/45 通过）、`cargo build --release --offline`、`managit check`（本仓库自检）、`engram check --strict`、`engram index` 与 `engram doctor --probe --strict-caps`。

## 未决决策与已知风险

- 远端免费私有组织暂未启用 branch ruleset，合入依赖 PR 检查与人工确认。
- 探针 `PROBE_OK` 反映用户配置命令的退出码，工具本身无法证明外部宿主机业务语义。

## 验证入口

- 单元与集成测试：`cargo test --offline`
- 释放构建：`cargo build --release --offline`
- 文档防漂移检查：`managit check`
- 个人知识库自检：`engram check --strict` 与 `engram doctor --strict-caps`

## 下一步建议阅读

- 上手与安装：[README](../../README.md)、[安装与多机配置指南](install-guide.md)、[Obsidian 使用与配置建议](obsidian-setup.md)
- 长期架构地图：[项目概述](overview.md)、[项目路线图](roadmap.md)
- 核心规格：[Vault Schema](../specs/official/vault-schema.md)、[CLI Protocol](../specs/official/cli-protocol.md)
