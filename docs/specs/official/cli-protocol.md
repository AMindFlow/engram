# CLI Protocol

> 状态：official | 维度：子命令接口、退出码与 Fail-Closed 门禁

## 1. 退出码契约

- `0`：执行成功（非 `--strict` 模式下允许 warning）。
- `1`：校验错误、写入安全门禁拦截或运行时错误。
- `2`：CLI 参数错误、配置文件或知识库解析失败、`engram.toml` 版本不支持、`--project` 未找到或有歧义。
- `3`：`engram context --require` 存在未加载且未被已加载文档 `incorporates` 涵盖的必需记录（`code: "MISSING_REQUIRED_RECORD"`）。
- `4`：`engram context --strict-caps` 或 `engram doctor --strict-caps` 存在 `UNRESOLVED_CAPABILITY` / `unbound_local_capabilities` 或 `PROBE_FAILED`（纯文档能力 `requires_local: false` 未绑本机时为 `PORTABLE_ONLY`，不触发失败；若同时缺失 `--require`，优先返回 `3`）。

## 2. 子命令与核心保证

- `engram init --target <dir> [--lang "<language>"] [--obsidian] [--allow-nonempty]`：创建默认目录结构、`engram.toml`、`AGENTS.md`/`CLAUDE.md`/`GEMINI.md`（含 `## Document Language` 约定段、必记内容触发规则与 `bind`/`doctor`/`--project` 入口），并输出本机 `~/.config/engram/config.toml` 配置提示；未传 `--lang` 时写入 `TBD` 占位并提示首写全局笔记前向用户确认语言（传递 `--lang` 时校验单行 `1..=64` 字符且禁 `TBD`/`unconfigured`/`unset`/`none` 占位值，越界按退出码 `2` 拦截）；`--obsidian` 写入相对 Markdown 链接配置。绝不覆盖既有文件或跟随目录符号链接。
- `engram new <core|taste|capability|craft|note|draft|brief> <slug|domain/slug|proj/topic> [--summary] [--facets] [--read-when] [--incorporates <ids>] [--supersedes <ids>] [--visual-ref] [--link <ids>] [--requires-local] [--body | --body-file] [--force]`：支持二级目录拆分（`<domain>/<topic>`）与项目子笔记（`note <proj>/<topic>` → `40-projects/<proj>/<topic>.md`）；写出路径推断后的最小 frontmatter（省略可由路径/文件名推断的 `id`/`kind`/`created`/`updated`、默认 `requires_local: false` / `status` 以及已传 `--facets` 时的默认 `read_when`）。`core` 始终规范落盘 `10-me/CORE.md`。
- `engram merge <target-id> [--summary] [--facets] [--read-when] [--incorporates <ids>] [--supersedes <ids>] [--link <ids>] [--append | --append-file]`：支持路径推断 ID 定位，对活跃策展文档（含 `note`）执行无损增量合并（保留最小 frontmatter，不重复回填 `updated:`/`id:`/`kind:`；拒绝符号链接及含未知键文档；将追加内容插入尾部中英文相关链接段之前）。
- `engram bind <slug> [--cwd <dir>] [--type repo|infra] [--cap <id[,id]>] [--apply <id[,id]>] [--constraint "<text>" (repeatable)] [--doc-lang "<language>"] [--summary "<=160 chars>"] [--notes | --body-file] [--update | --force]`：严格单向被动写入知识库项目 Overlay，输出最小 frontmatter（省略默认 `id`/`kind`/`type: repo`/`status: active`/`updated` 与空列表，保留显式非默认值）；自动在 `<!-- engram:bindings:start/end -->` 区块内按 `doc_language` 渲染中英文标题与相对 Markdown 链接（若正文已以 `# `/`## ` 开头则不额外包空 `## Notes`/`## 备注`）。
- `engram capture --category ... --authority ... --scope ... --summary ... [--slug] [--link <id[,id]>] [--body | --body-file]`：自动生成可读文件名（`YYYY-MM-DD-<category>-<slug>-<6char>.md`）并写入最小 frontmatter（省略可由文件名推断的 `id`/`kind`/`category`/`created` 与默认 `scope: global`）；正文补齐 `# <summary>` 与 `## Related`；`pitfall`/`decision` 正文过短（`<40` 字符）输出告警；落盘前拦截密钥、硬编码主目录与越界/缺失 `visual_ref`；原子发布并打印 `engram-ref:`。
- `engram inbox [--format text|json]`：只读蒸馏面板，汇总策展文档计数、待蒸馏与已蒸馏原子卡、缺失 `20-env/` 卡片的 `undocumented_capabilities`，以及按 `(scope, category)` 分组且达 `>=3` 条即标记 `[READY_TO_DISTILL]` 的簇与建议命令（`global / pitfall` 仅建议归入 `craft`）。
- `engram context [--cwd] [--project <slug|id>] [--facets] [--budget <section+meta chars>] [--require] [--probe] [--strict-caps] [--format md|json]`：支持 `--project` 显式选中纯 `type: infra` 非代码仓专题或覆盖 `--cwd` 匹配；存在 `--facets` 时自动加载面匹配的活跃个人 `kind: taste` 文档全文；对 `incorporated_by` 原子卡先尝试自动加载归属文档（`core`/`taste`/`craft`/`capability` 或当前命中的 `project`），仅当归属文档已加载或因预算省略时才抑制原原子卡（若归属文档超出作用域未能加载则保留原原子卡并告警，防止蒸馏失忆）；回执返回 `global_doc_language` 与 `project_doc_language`；默认预算 `28000` 字符，发生裁剪时输出带建议 `--budget` 的显著告警；未匹配项目时仍按当前本机能力集合纳入面匹配的 `cap:*` 原子卡并对缺失 `20-env/` 卡片发出告警；精准冲突检测剔除 `cap:`/`repo:` 作用域自身词元，仅对权威张力或同主题/反极性规则告警。
- `engram check [--strict] [--format text|json]`：基于“显式 frontmatter 优先 + 路径/文件名推断补全”执行校验；允许 `taste`/`capability`/`craft` 使用 `facets` 或 `read_when` 之一；支持 `kind: note` 及其空洞检查；策展文档超软行数预算时附带按主题拆分子文档建议；同时检查角色目录、`.obsidian/app.json`、root 桥接、`doc_language`、活跃 `core` 规范路径、ID 唯一性、活跃引用、链接/wikilink、`<16x16` 占位图、残留脚手架注释、空正文 `pitfall`/`decision` 与密钥。
- `engram doctor [--probe] [--strict-caps] [--format text|json]`：汇总本机配置、知识库健康、`global_doc_language`、技能安装状态、活跃项目引用的 `PORTABLE_ONLY` 与未绑定 `unbound_local_capabilities`、缺失 `20-env/` 卡片的 `undocumented_capabilities`、`inbox_pending_atoms`，以及可选探针结果（`PROBE_OK` 仅代表用户配置探针命令的退出码）。
