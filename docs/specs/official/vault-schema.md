# Vault Schema

> 状态：official | 维度：知识库结构、配置文件与 frontmatter 契约

## 1. 同步无关原则

- 对 `engram` 与所有 Agent Harness 而言，知识库只是本机上一个额外纳管的目录；目录名可自定义，是否使用云盘同步对内核完全透明。
- 禁止在工具代码或默认模板中硬编码任何特定同步盘名称或用户个人目录名。

## 2. 本机配置（`~/.config/engram/config.toml`）

- 查找优先级：`--config` > `$ENGRAM_CONFIG` > `$HOME/.config/engram/config.toml`。
- 知识库解析优先级：`--vault`（路径或 `[vaults.<name>]`）> `$ENGRAM_VAULT` > `default_vault`。
- `[capabilities.<id>]` 仅保存在本机，承载 `description`、`probe`、`host` 及任意键值元数据；输出给上下文或自检时自动脱敏含 `secret`/`token`/`password`/`api_key`/`credential`/`private_key`/`auth` 的键。

## 3. 知识库配置（`<vault>/engram.toml`）

- `version = 1`；不匹配版本按退出码 `2` Fail-Closed。
- `[roles]` 定义 9 个逻辑角色默认映射：`atoms` (`00-inbox/atoms`)、`captures` (`00-inbox/captures`)、`me` (`10-me`)、`env` (`20-env`)、`craft` (`30-craft`)、`projects` (`40-projects`)、`workbench` (`50-workbench`)、`archive` (`90-archive`)、`assets` (`99-assets`)。
- `[ignore].dirs` 与内置保护角色（`captures`、`archive`、`assets`）及 `.git`、`.obsidian`、`.trash` 一律跳过索引。
- `[budgets]` 定义软行数阈值与默认上下文字符预算。

## 4. 受管文档 Frontmatter

- 使用严格有界 YAML 子集（默认含分隔符 `<=20` 行，禁 Tab 缩进、重复键、块标量 `|`/`>`）。
- 机器引用文档以稳定 `id:` 解耦物理路径；普通正文 Markdown 链接仅服务于人类图谱浏览，绝不自动递归加载。
- 原子观察卡使用 `obs-YYYYMMDD-<6-base36>` 抗冲突 ID，并通过 `incorporates` / `supersedes` 实现乱序同步下的确定性抑制。
- 常青文档不依赖知识库内的静态模板目录，统一由 `engram new <kind> <slug>` 内置生成；`AGENTS.md` 与 `skills/engram/SKILL.md` 声明必记内容触发规则（踩坑记录、排障思路、用户纠正/审美、环境发现、架构取舍）。
- 视觉参考资产（`visual_ref`）须位于知识库内且避开 `captures`；`engram context` 会读取图片头信息（PNG/GIF/JPEG/WebP），若尺寸 `<16x16 px` 则发出占位图不可用告警。
