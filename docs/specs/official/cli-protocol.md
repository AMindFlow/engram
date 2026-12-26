# CLI Protocol

> 状态：official | 维度：子命令接口、退出码与 Fail-Closed 门禁

## 1. 退出码契约

- `0`：执行成功（非 `--strict` 模式下允许 warning）。
- `1`：校验错误、写入安全门禁拦截或运行时错误。
- `2`：CLI 参数错误、配置文件或知识库解析失败、`engram.toml` 版本不支持。
- `3`：`engram context --require` 存在未加载且未被已加载文档 `incorporates` 涵盖的必需记录（`code: "MISSING_REQUIRED_RECORD"`）。
- `4`：`engram context --strict-caps` 或 `engram doctor --strict-caps` 存在 `UNRESOLVED_CAPABILITY` / `unbound_local_capabilities` 或 `PROBE_FAILED`（纯文档能力 `requires_local: false` 未绑本机时为 `PORTABLE_ONLY`，不触发失败；若同时缺失 `--require`，优先返回 `3`）。

## 2. 子命令与核心保证

- `engram init --target <dir> [--obsidian] [--allow-nonempty]`：创建默认目录结构、`engram.toml`、`AGENTS.md`/`CLAUDE.md`/`GEMINI.md`（含必记内容触发规则与 `bind`/`doctor` 入口）；`--obsidian` 写入相对 Markdown 链接配置。绝不覆盖既有文件或跟随目录符号链接。
- `engram new <core|taste|capability|craft|draft|brief> <slug> [--summary] [--facets] [--read-when] [--requires-local] [--force]`：内置脚手架模板（使用 HTML 注释提示，不污染 `context` 预算；仅 `--requires-local` 时写入 Local Binding Contract；`brief` 默认 `status: pending-review`；剥离前缀后为空或 `-` 按退出码 `2` 报错）。
- `engram bind <slug> [--cwd <dir>] [--type repo|infra] [--cap <id[,id]>] [--apply <id[,id]>] [--constraint "<text>" (repeatable)] [--force]`：严格单向被动写入知识库项目 Overlay，绝不修改 `--cwd`；拒绝绑定包含知识库自身的目录及越界符号链接。
- `engram capture --category ... --authority ... --scope ... --summary ...`：落盘前拦截常见密钥模式（精确标明触发字段而不回显明文）、硬编码用户主目录路径及越界/私有/缺失 `visual_ref`；对 `<16x16 px` 占位图在写入期输出非阻断 stderr 告警；采用临时文件 + `sync_all` + `hard_link` 无覆盖原子发布并打印 `engram-ref:`。
- `engram context [--cwd] [--facets] [--budget <section+meta chars>] [--require] [--probe] [--strict-caps] [--format md|json]`：剥离 HTML 注释提示后按 `constraints` → `core` → `project`+同目录匹配文档 → `requires_cap`+本机能力解析 → `applies` → 活跃 `atoms` → 候选预览（与 `omitted_by_budget` 去重）装配；冲突检测覆盖全部候选原子卡（即使被预算裁剪）；输出固定含 `vault` 根路径、`suppressed_records`（ID+原因）、`diagnostics` 计数行、`summary`/元信息/`updated` 与视觉资产信息。
- `engram check [--strict] [--format text|json]`：校验角色目录存在性（提示 Obsidian 重命名更新 `[roles]`）、`.obsidian/app.json`、root 桥接文件、frontmatter、ID 唯一性、活跃引用（允许 `incorporates`/`supersedes` 指向已归档或已删除 ID）、相对链接、wikilink 歧义/断链、密钥与软预算，并报告有效排除目录。
- `engram doctor [--probe] [--strict-caps] [--format text|json]`：汇总本机配置、知识库健康、技能安装状态、活跃项目未绑定的本机必需能力（`unbound_local_capabilities`）与可选探针结果。
