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
- `[budgets]` 定义软行数阈值与默认上下文字符预算（`atom_lines = 100`，`default_context_chars = 28000`）。

## 4. 受管文档 Frontmatter

- 使用严格有界 YAML 子集（默认含分隔符 `<=20` 行，禁 Tab 缩进、重复键、块标量 `|`/`>`）。
- **路径优先最小 Frontmatter（向后兼容）**：`engram` 在加载时自动从目录角色与文件名推断缺失的 `kind`、`id`、`category`、`created` 与默认值（`scope: global`、`type: repo`、`status: active`/`draft`/`pending-review`），显式 frontmatter 始终优先（移动文件时可用显式 `id:` 固定引用）。
- **单主题与成长拆分**：`10-me/CORE.md` 保持精简总览；`10-me/`、`20-env/`、`30-craft/` 支持 `<domain>/<topic>.md` 二级拆分；复杂项目在 `40-projects/<slug>/<topic>.md` 拆出 `note` 子笔记，`engram context` 仅在该项目命中且 `facets` 重叠时按需加载。
- 根 `AGENTS.md` 保持英文骨架，并在 `## Document Language` 段记录用户确认的 `Global vault language`（未确认时默认为 `TBD`）；项目 Overlay 支持可选 `doc_language` 字段记录项目文档语言，YAML 键/枚举、稳定 ID 与 ASCII 文件名保持可移植，正文按约定语言撰写。
- 机器引用文档以有效 `id:`（显式或路径推断）解耦物理路径；普通正文 Markdown 链接仅服务于人类图谱浏览，绝不自动递归加载。
- 原子观察卡使用 `obs-YYYYMMDD-<6-base36>` 抗冲突 ID，文件名采用可读形式 `YYYY-MM-DD-<category>-<slug>-<6char>.md`（未传 `--slug` 时从 `--summary` 自动提取 ASCII slug），并通过 `incorporates` / `supersedes` 实现乱序同步下的确定性抑制。
- 常青文档不依赖知识库内的静态模板目录，统一由 `engram new <kind> <slug>` 内置生成（支持 `--body`/`--body-file`/`--incorporates`/`--link` 一步写出完整文档）；`engram check --strict` 对空洞策展文档、残留脚手架注释及空正文 `pitfall`/`decision` 原子卡发出警告。
- `engram bind` 生成的项目 Overlay 正文包含 `<!-- engram:bindings:start/end -->` 标记块，自动把 `requires_cap` 与 `applies` 渲染为可点击的相对 Markdown 链接并按 `doc_language` 本地化标题；`--update` 仅刷新标记块并无损保留其余人工正文。
- `engram context` 遵循“替代文档未加载时不静默抑制原记录”原则：面匹配的个人 `taste` 自动全文加载；`incorporated_by` 归属文档若在作用域外未能加载，原原子卡继续保留并告警。
- 视觉参考资产（`visual_ref`）须位于知识库内且避开 `captures`；`engram context` 会读取图片头信息（PNG/GIF/JPEG/WebP），若尺寸 `<16x16 px` 则发出占位图不可用告警。
