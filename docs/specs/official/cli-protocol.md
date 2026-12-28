# CLI Protocol

> 状态：official | 维度：子命令接口、退出码与 Fail-Closed 门禁

## 1. 退出码契约

- `0`：执行成功（非 `--strict` 模式下允许 warning）。
- `1`：校验错误、写入安全门禁拦截或运行时错误。
- `2`：CLI 参数错误、配置文件或知识库解析失败、`engram.toml` 版本不支持、`--project` 未找到或有歧义。
- `3`：`engram context --require` 存在未加载且未被已加载文档 `incorporates` 涵盖的必需记录（`code: "MISSING_REQUIRED_RECORD"`）。
- `4`：`engram context --strict-caps` 或 `engram doctor --strict-caps` 存在 `UNRESOLVED_CAPABILITY` / `unbound_local_capabilities` 或 `PROBE_FAILED`（纯文档能力 `requires_local: false` 未绑本机时为 `PORTABLE_ONLY`，不触发失败；若同时缺失 `--require`，优先返回 `3`）。

## 2. 子命令与核心保证（共 10 个）

- `engram init --target <dir> [--lang "<language>"] [--obsidian] [--allow-nonempty]`：创建默认目录结构、`engram.toml`、根与 4 个域 `INDEX.md`、`AGENTS.md`/`CLAUDE.md`/`GEMINI.md`（含 `## Document Language` 约定段与核心规则），并输出本机 `~/.config/engram/config.toml` 配置提示；未传 `--lang` 时写入 `TBD` 占位（传 `--lang` 时校验单行 `1..=64` 字符且禁占位值，越界按退出码 `2` 拦截）；`--obsidian` 写入相对 Markdown 链接配置。绝不覆盖既有文件或跟随目录符号链接。
- `engram new <core|taste|capability|craft|note|draft|brief> [slug|domain/slug|proj/topic] --summary "<=100 chars>" [--read-when "<triggers + exclusions>"] [--facets <csv>] [--incorporates <ids>] [--supersedes <ids>] [--visual-ref] [--link <ids>] [--requires-local] [--body | --body-file] [--force]`：`core` 可省略 slug 并规范落盘 `10-me/CORE.md`；`taste`/`capability`/`craft`/`note` 必填 `--read-when`，`--facets` 为可选排序信号；所有写入校验 `--summary` 为单行 `1..=100` 字符、拒绝保留 basename `INDEX`（含前缀剥离与嵌套路径），并在写入成功后静默同步 `INDEX.md`（索引同步异常仅告警，不误报主文档失败）。
- `engram merge <target-id> [--summary "<=100 chars>"] [--facets] [--read-when] [--incorporates <ids>] [--supersedes <ids>] [--link <ids>] [--append | --append-file]`：支持路径推断 ID 定位，对活跃策展文档（含 `note`）执行无损增量合并（保留最小 frontmatter，校验 `--summary` 单行 `1..=100` 字符，拒绝符号链接及未知键文档，将追加内容插入尾部相关链接段之前），并在写入成功后静默同步 `INDEX.md`。
- `engram bind <slug> [--cwd <dir>] [--type repo|infra] [--cap <id[,id]>] [--apply <id[,id]>] [--constraint "<text>" (repeatable)] [--doc-lang "<language>"] [--summary "<=100 chars>"] [--notes | --body-file] [--update | --force]`：严格单向被动写入知识库项目 Overlay，传 `--summary` 时校验单行 `1..=100` 字符；在 `<!-- engram:bindings:start/end -->` 内按 `global_doc_language`（而非项目 `doc_language`）渲染中英文标题与纯相对 Markdown 链接（不静态复制摘要）；`--update` 仅刷新标记块并保留人工正文；写入后静默同步 `INDEX.md`（跳过受保护 checkout 内写入）。
- `engram index`：同步所有受管 `INDEX.md` 的 `<!-- engram:index:start/end -->` 区块（条目在前、槽位/维护提示在后，中文书房多文件项目渲染 `· [目录]`，英文/`TBD` 渲染 `· [index]`）；对未改动默认脚手架安全升级布局或按已确认语言本地化（`TBD` 期间仅原位升级未改动英文 `0.0.15`–`0.0.16` 脚手架），区块外任何人工字节（含 CRLF 与额外空行）逐字节保留；无变化时输出 `indexes: up to date`。
- `engram capture --category ... --authority ... --scope ... --summary "<=160 chars>" [--slug] [--facets] [--link <id[,id]>] [--visual-ref] [--body | --body-file]`：自动生成可读文件名（`YYYY-MM-DD-<category>-<slug>-<6char>.md`）并写入最小 frontmatter；`pitfall`/`decision` 正文过短（`<40` 字符）输出告警；落盘前拦截密钥、硬编码主目录与越界/缺失 `visual_ref`；原子发布并打印 `engram-ref:`。
- `engram inbox [--format text|json]`：只读蒸馏面板，汇总策展文档计数、待蒸馏与已蒸馏原子卡、缺失 `20-env/` 卡片的 `undocumented_capabilities`，以及按 `(scope, category)` 分组且达 `>=3` 条即标记 `[READY_TO_DISTILL]` 的簇与建议命令。
- `engram context [--cwd] [--project <slug|id>] [--facets] [--budget <chars>] [--require] [--probe] [--strict-caps] [--format md|json]`：执行混合 L0/L1 装配。L0 加载 `CORE.md`、命中项目 `README.md`、`constraints`、`requires_cap` 文档与本机绑定、受限活跃原子卡（`<=10` 条且 `<=30%` 预算），以及显式 `--require` 项；其余活跃候选（`bound`/`project`/`matched`/`discoverable`/`atom-overflow`）输出在 L1 `Available to Read` 并渲染 `read_when`。回执包含 `global_doc_language`、`project_doc_language`、`inbox_pending`、`atom_overflow_count`、`populated_indexes`、`available_facets` 与兼容占位字段 `conflicts: []`（已移除伪语义冲突启发式）。对 `incorporated_by` 原子卡，当归属文档已加载于 L0、因预算省略，或处于 L1 可发现范围（全局常青文档、当前命中项目 `README` 或当前项目目录内活跃文档）时直接抑制原原子卡而不把 L1 归属文档拉入 L0；仅当归属文档超出合格范围时保留原原子卡并告警。默认预算 `28000` 字符，裁剪时显著告警。
- `engram check [--strict] [--format text|json]`：基于“显式 frontmatter 优先 + 路径/文件名推断补全”校验角色目录、`.obsidian/app.json`、root 桥接、`doc_language`、活跃 `core` 规范路径与软预算（`60` 行 / `2400` 字符）、ID 唯一性、活跃引用、链接/wikilink、`<16x16` 占位图、残留脚手架注释、空洞策展文档与空正文 `pitfall`/`decision`、密钥；同时对 `taste`/`capability`/`craft`/`note` 缺失 `read_when` 报 WARN、非原子 `summary > 100` 字符报 WARN（`> 160` 报 ERROR）、`INDEX.md` 标记异常或漂移报 WARN。
- `engram doctor [--probe] [--strict-caps] [--format text|json]`：汇总本机配置、知识库健康、`global_doc_language`、技能安装状态、活跃项目引用的 `PORTABLE_ONLY` 与未绑定 `unbound_local_capabilities`、缺失 `20-env/` 卡片的 `undocumented_capabilities`、`inbox_pending_atoms`，以及可选探针结果（`PROBE_OK` 仅代表用户配置探针命令的退出码）。
