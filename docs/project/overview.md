---
summary: 记录 engram 仓库的长期定位、范围边界、领域术语、技术栈姿态、架构地图与文档权属。
read_when:
  - 首次了解 engram 目标、范围边界或核心领域术语
  - 规划跨模块架构改动或确认模块与文档权属
  - 更新项目长期定位、技术栈或顶层架构地图
---

# 项目概述

> 本文件仅记录长期稳定的项目事实，保持精简，不记录短期进展或临时任务状态。

## 项目名片

- **项目名称**：`engram`
- **项目类型**：`Zero-runtime portable AI memory CLI and agent skill`
- **核心简介**：Cross-harness Obsidian-compatible Markdown memory protocol and static Rust CLI with local capability binding and handoff receipts.

## 项目目标与价值

- 让多套 AI Coding Harness（Codex、AGY、pi agent、dsh 等）共享同一套人类可读、可被 Obsidian 浏览编辑的本地知识库目录（用户可保持纯本地，也可自行使用 Google Drive/iCloud/Syncthing 等同步工具跨设备同步）。
- 做到“代码的归代码，经验的归经验”：`engram` 与任何代码仓治理工具互不感知、互不影响，代码仓永不反向依赖 `engram`，`engram` 通过规范化 Git remote 或便携路径被动绑定代码仓。
- 用可安装的单一静态 Rust 二进制提供确定性的上下文装配回执、本机非同步能力解析（Fail-Closed）、写入前隐私/密钥门禁与防漂移体检。

## 范围边界

- **范围内**：`engram` Rust CLI（`init`、`context`、`capture`、`inbox`、`new`、`merge`、`bind`、`index`、`check`、`doctor`）、通用伴生技能 `skills/engram/SKILL.md`、基于临时合成 Fixture 的自动化测试套件与本仓库治理文档。
- **范围外**：托管云同步服务、内置图谱 GUI（交由 Obsidian 承担）、专有数据库或常驻守护进程；不向任何目标业务代码仓写入 `engram` 配置或依赖。

## 领域术语

| 术语 | 定义 |
| --- | --- |
| Vault | 由 `engram.toml` 声明角色映射的本地纯文本 Markdown 知识库目录（名称可自定义，同步方式无关）。 |
| Atom | 写入 `atoms` 角色的不可变原子观察卡（`obs-YYYYMMDD-<6-base36>`），落盘即对下一次 `context` 可见。 |
| Context Receipt | `engram context` 输出顶部的结构化回执，记录命中项目、约束、加载 ID、能力状态、冲突、预算裁剪与缺失必需项。 |
| Local Capability Binding | 仅存于本机 `~/.config/engram/config.toml`（永不进同步知识库）的 `[capabilities.<id>]` 实例绑定与只读健康探针。 |

## 技术姿态与架构地图

- **技术栈基线**：`Rust 2021 (serde, toml, serde_json) + Markdown protocol`
- **主要目录与模块边界**：
  - `src/cli.rs`、`src/main.rs`、`src/lib.rs`：命令行入口与退出码契约（`0/1/2/3/4`）。
  - `src/config.rs`：本机配置与 `<vault>/engram.toml` 解析、能力敏感键脱敏。
  - `src/frontmatter.rs`：严格有界 YAML frontmatter 子集解析与安全引号编码。
  - `src/vault.rs`：遵循角色忽略边界的知识库遍历、ID 索引与 `incorporates`/`supersedes` 抑制计算。
  - `src/project_match.rs`：Git remote URL 归一化与被动项目匹配（遇歧义绝不静默猜测）。
  - `src/context.rs`：混合 L0/L1 上下文装配、本机能力探针、回执与 `--require` 校验（保留 `conflicts: []` 兼容字段）。
  - `src/capture.rs`、`src/inbox.rs`：写入前密钥/路径门禁、原子 `hard_link` 发布、`engram-ref:` 输出与只读蒸馏簇统计。
  - `src/new.rs`、`src/merge.rs`、`src/index.rs`：内置无模板策展文档生成、无损增量合并与受管 `INDEX.md` 区块同步/安全脚手架升级。
  - `src/check.rs`：角色目录、`.obsidian/app.json`、ID 引用、相对链接/wikilink、`read_when`/`summary`/`CORE`/索引漂移、密钥与软预算校验。
  - `src/init.rs`、`src/bind.rs`、`src/doctor.rs`：骨架初始化、单向无侵入绑定与环境自检。
  - `skills/engram/SKILL.md`：跨 Harness 可移植操作协议。
  - `tests/`：完全依赖临时合成 Fixture 的端到端与模块测试。

## 文档权属

- 上手与发布入口：[README](../../README.md)、[CHANGELOG](../../CHANGELOG.md)
- 项目路线图：[项目路线图](roadmap.md)
- 项目动态基线：[当前状态](current-state.md)
- 需求入口：[需求总览](../requirements/overview.md)
- 规格文档目录：[规格目录规则](../specs/AGENTS.md)
- 正式规格：[Vault Schema](../specs/official/vault-schema.md)、[CLI Protocol](../specs/official/cli-protocol.md)
- 安装与配置指南：[安装与多机配置指南](install-guide.md)、[Obsidian 使用与配置建议](obsidian-setup.md)
- 开发与交付流程：[SDD 流程](../workflow/sdd.md)、[GitHub Flow](../workflow/git.md)
