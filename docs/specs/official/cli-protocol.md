# CLI Protocol

> 状态：official | 维度：子命令接口、退出码与 Fail-Closed 门禁

## 1. 退出码契约

- `0`：执行成功（非 `--strict` 模式下允许 warning）。
- `1`：校验错误、写入安全门禁拦截或运行时错误。
- `2`：CLI 参数错误、配置文件或知识库解析失败、`engram.toml` 版本不支持。
- `3`：`engram context --require` 存在未加载且未被已加载文档 `incorporates` 涵盖的必需记录（`MISSING_REQUIRED_RECORD`）。
- `4`：`engram context --strict-caps` 存在 `UNRESOLVED_CAPABILITY` 或 `PROBE_FAILED`（若同时缺失 `--require`，优先返回 `3`）。

## 2. 子命令与核心保证

- `engram init --target <dir> [--obsidian] [--allow-nonempty]`：创建默认目录结构、`engram.toml`、`AGENTS.md`/`CLAUDE.md`/`GEMINI.md`；`--obsidian` 写入相对 Markdown 链接配置。绝不覆盖既有文件。
- `engram bind <slug> [--cwd <dir>] [--type repo|infra] [--cap ...] [--apply ...] [--constraint ...] [--force]`：严格单向被动写入知识库项目 Overlay，绝不修改 `--cwd`；拒绝绑定包含知识库自身的目录及越界符号链接。
- `engram capture --category ... --authority ... --scope ... --summary ...`：落盘前拦截常见密钥模式、硬编码用户主目录路径及越界/缺失 `visual_ref`；采用临时文件 + `sync_all` + `hard_link` 无覆盖原子发布并打印 `engram-ref:`。
- `engram context [--cwd] [--facets] [--budget] [--require] [--probe] [--strict-caps] [--format md|json]`：按 `constraints` → `core` → `project`+同目录匹配文档 → `requires_cap`+本机能力解析 → `applies` → 活跃 `atoms`（`user-confirmed` 优先、`agent-inferred` 其次、新者优先、冲突显式告警）→ 候选预览装配，并固定输出完整 Context Receipt。
- `engram check [--strict] [--format text|json]`：校验角色目录存在性、`.obsidian/app.json`、root 桥接文件、frontmatter、ID 唯一性、活跃引用（允许 `incorporates`/`supersedes` 指向已归档或已删除 ID）、相对链接、wikilink 歧义/断链、密钥与软预算。
- `engram doctor [--probe] [--format text|json]`：汇总本机配置、知识库健康、技能安装状态与可选探针结果。
