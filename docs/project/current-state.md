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

- **当前阶段** 进入 `0.1.x+` 观察期。`v0.1.1` 调整[技能发现与项目记录](../specs/official/skill-routing.md)，加入 Codex 安装提醒。CLI 命令与知识库格式不变。
- **默认分支** [AMindFlow/engram](https://github.com/AMindFlow/engram) 的 `main`。预编译包面向 macOS Apple Silicon，另有独立技能 ZIP。两者同版并提供 SHA-256。
- **合并策略** 按 [GitHub Flow](../workflow/git.md) 对齐主线、评审和复验。没有远端 CI 时在本地验证后通过 PR 合入。

## 阶段焦点

- 通过日常使用观察技能是否在改动前加载正确项目，以及收尾时是否纠正过期约定、保留一次性例外的边界。按[项目路线图](roadmap.md)评估后续改进。

## 未决决策与已知风险

- 部分 Codex 会话展示技能名和路径，省略简介。只复制文件的工具不会执行[安装检查](install-guide.md#codex-安装检查)。用新会话验证是否触发，单次试验结果不外推到其他宿主。
- 探针 `PROBE_OK` 反映用户配置命令的退出码，工具本身无法证明外部宿主机业务语义。

## 验证入口

- 单元与集成测试 `cargo test --offline --locked`
- 发布构建 `cargo build --release --offline --locked`
- 技能验证按[隔离项目复查步骤](../specs/official/skill-routing.md#用-demo-项目复查技能)操作。核对两种发布包的 `SKILL.md` 与同版源码一致，并在移走解压目录后复验。
- 文档防漂移检查：`managit check`
- 个人知识库自检：`engram check --strict` 与 `engram doctor --strict-caps`

## 下一步建议阅读

- 上手与安装：[README](../../README.md)、[安装与多机配置指南](install-guide.md)、[Obsidian 使用与配置建议](obsidian-setup.md)
- 长期架构地图：[项目概述](overview.md)、[项目路线图](roadmap.md)
- 核心规格：[Vault Schema](../specs/official/vault-schema.md)、[CLI Protocol](../specs/official/cli-protocol.md)
