# Vault Schema

> 状态：official | 维度：知识库结构、配置文件、索引路由与 frontmatter 契约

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
- `[budgets]` 定义软阈值与默认上下文字符预算：`core_lines = 60`、`core_chars = 2400`、`doc_lines = 150`、`atom_lines = 100`、`frontmatter_lines = 20`、`default_context_chars = 28000`。

## 4. 规范槽位与按需扩展（禁空占位）

- **`10-me/`**：`CORE.md`（3 个固定章节：`Identity & Role`、`Communication & Delivery`、`Working Boundaries & Language`，软预算 `<=60` 行 / `2400` 字符，不放手工路由链接）+ 按需扩展 `taste-*.md`、`habits-*.md`。
- **`20-env/`**：`local-machine.md`、`toolchains.md`、`remote-hosts.md` + 按需扩展 `<capability>.md`（仅存非密钥可移植描述，私有主机/实例绑定留在本机配置）。
- **`30-craft/`**：`<topic>.md` 或 `<domain>/<topic>.md`，仅在验证通过、机制非显而易见且跨项目可复用时创建。
- **`40-projects/<slug>/`**：精简 `README.md`（目标、优先级、恢复入口、已确认的 `doc_language`、绑定）；确有独立检索价值时才拆 `decisions.md`、`verification.md` 或 `<topic>.md`，不强制凑多文件。

## 5. 目录级 `INDEX.md` 路由

- `engram init` 创建根 `INDEX.md` 与 4 个域目录 `INDEX.md`；当项目出现活跃子笔记或嵌套子目录时，懒生成 `<projects>/<slug>/INDEX.md` 与相应子目录 `INDEX.md`。
- 域与子目录 `INDEX.md` 采用**条目在前、维护提示在后**布局：受管区块 `<!-- engram:index:start/end -->` 位于标题与简短说明之后、槽位/同步提示之前；区块外人工正文逐字节保留（含 CRLF 与额外空行）。
- 多文件项目在 `40-projects/INDEX.md` 附带本地化子索引入口（中文书房 `· [目录]`，英文/`TBD` `· [index]`）。仅当文件内容与未改动默认脚手架字节完全一致时，`engram index` 才安全升级布局或按已确认语言本地化。

## 6. 受管文档 Frontmatter 与路由契约

- 使用严格有界 YAML 子集（默认含分隔符 `<=20` 行，禁 Tab 缩进、重复键、块标量 `|`/`>`）。
- **路径优先最小 Frontmatter（向后兼容）**：`engram` 在加载时从目录角色与文件名推断缺失的 `kind`、`id`、`category`、`created` 与默认值（`scope: global`、`type: repo`、`status: active`/`draft`/`pending-review`），显式字段始终优先。
- **路由级元数据契约**：
  - `filename`：稳定主题名词（如 `local-machine.md`，避免单项目临时状态名）。
  - `summary`：短主题标签（推荐 `<=80` 字符；非原子文档写入上限 `100` 字符，原子卡上限 `160` 字符；不塞规则正文）。
  - `read_when`：`taste`、`capability`、`craft`、`note` 必填，写明触发时机与排除边界。
  - `facets`：可选排序信号（不隐藏未命中文档）。
  - `status: archived`：过时或仅属代码仓的条目可优雅退场（`context` 跳过、`inbox` 不计、保留历史链接）。
- **语言拆分与纯链接**：根 `AGENTS.md` 保持英文骨架并在 `## Document Language` 记录 `Global vault language`（未确认时为 `TBD`），该语言统一管辖全部个人知识库笔记及生成标题（含 `40-projects/<slug>/` 的绑定段标题与 `INDEX.md`）。项目 `doc_language` 仅记录对应代码仓自身文档语言，绝不由 `global_doc_language` 推断。`bind` 与 `--link` 只写纯相对 Markdown 链接（不静态复制目标摘要）；普通正文链接仅供人类浏览图谱，绝不递归加载。
- **混合 L0/L1 上下文装配**：`engram context` 的 L0 加载 `CORE.md`、命中项目的 `README.md`、`constraints`、`requires_cap` 文档与本机绑定、受限活跃原子卡（`<=10` 条且不超过预算 30%），以及显式 `--require` 项；其余候选项进入 L1 `Available to Read`，按 `bound` → `project` → `matched` → `discoverable` → `atom-overflow` 排序并展示 `path`、`summary`、`read_when`。`conflicts=0`、`check=0`、`inbox=0` 仅证明确定性结构合规，不代表自然语言零矛盾。
- **原子卡与视觉参考**：原子观察卡使用 `obs-YYYYMMDD-<6-base36>` 抗冲突 ID 与可读文件名 `YYYY-MM-DD-<category>-<slug>-<6char>.md`，通过 `incorporates`/`supersedes` 实现乱序同步下的确定性抑制（归属文档已加载于 L0、因预算省略或在 L1 可发现范围——全局常青文档、当前项目 `README` 或当前项目目录内活跃笔记——内时抑制原原子卡且不强拉 L1 正文进 L0；仅当归属文档超出合格范围时保留原原子卡并告警）。`visual_ref` 须位于知识库内且避开 `captures`，`context` 读取图片头信息并对 `<16x16 px` 占位图告警。
- **无静态模板依赖**：常青文档统一由 `engram new` 内置生成；`check --strict` 检查空洞文档、残留脚手架注释、空正文 `pitfall`/`decision` 原子卡、`read_when` 缺失、`summary` 超长、`CORE.md` 软预算与 `INDEX.md` 漂移。
