# CLI Protocol

> 状态：official | 维度：子命令接口、退出码与 Fail-Closed 门禁

## 1. 退出码契约

- `0`：执行成功（非 `--strict` 模式下允许 warning）。
- `1`：校验错误、写入安全门禁拦截或运行时错误。
- `2`：CLI 参数错误、配置文件或知识库解析失败、`engram.toml` 版本不支持。
- `3`：`engram context --require` 存在未加载且未被已加载文档 `incorporates` 涵盖的必需记录（`code: "MISSING_REQUIRED_RECORD"`）。
- `4`：`engram context --strict-caps` 存在 `UNRESOLVED_CAPABILITY` 或 `PROBE_FAILED`（纯文档能力 `requires_local: false` 未绑本机时为 `PORTABLE_ONLY`，不触发失败；若同时缺失 `--require`，优先返回 `3`）。

## 2. 子命令与核心保证

- `engram init --target <dir> [--obsidian] [--allow-nonempty]`：创建默认目录结构、`engram.toml`、`AGENTS.md`/`CLAUDE.md`/`GEMINI.md`（含必记内容触发规则）；`--obsidian` 写入相对 Markdown 链接配置。绝不覆盖既有文件或跟随目录符号链接。
- `engram new <core|taste|capability|craft|draft|brief> <slug> [--summary] [--facets] [--read-when] [--requires-local] [--force]`：内置脚手架模板（避免知识库静态模板漂移），直接生成可通过 `engram check --strict` 的骨架（`craft` 含 Symptom/Diagnostic Path/Root Cause/Verified Fix 排障结构）。
- `engram bind <slug> [--cwd <dir>] [--type repo|infra] [--cap <id[,id]>] [--apply <id[,id]>] [--constraint "<text>"] [--force]`：严格单向被动写入知识库项目 Overlay，绝不修改 `--cwd`；拒绝绑定包含知识库自身的目录及越界符号链接。
- `engram capture --category ... --authority ... --scope ... --summary ...`：落盘前拦截常见密钥模式（精确标明触发字段而不回显明文）、硬编码用户主目录路径及越界/私有/缺失 `visual_ref`；采用临时文件 + `sync_all` + `hard_link` 无覆盖原子发布并打印 `engram-ref:`。
- `engram context [--cwd] [--facets] [--budget] [--require] [--probe] [--strict-caps] [--format md|json]`：按 `constraints` → `core` → `project`+同目录匹配文档 → `requires_cap`+本机能力解析 → `applies` → 活跃 `atoms` → 候选预览装配。输出顶部固定包含含 `vault` 根路径的 Context Receipt；每个加载段落保留 `summary`、元信息与视觉资产尺寸/占位符告警；`missing_required` 在 JSON 与 MD 均包含 `MISSING_REQUIRED_RECORD`。
- `engram check [--strict] [--format text|json]`：校验角色目录存在性（提示 Obsidian 重命名更新 `[roles]`）、`.obsidian/app.json`、root 桥接文件、frontmatter、ID 唯一性、活跃引用（允许 `incorporates`/`supersedes` 指向已归档或已删除 ID）、相对链接、wikilink 歧义/断链、密钥与软预算，并报告跳过的忽略目录。
- `engram doctor [--probe] [--format text|json]`：汇总本机配置、知识库健康、技能安装状态、活跃项目未绑定的本机必需能力（`unbound_local_capabilities`）与可选探针结果。
