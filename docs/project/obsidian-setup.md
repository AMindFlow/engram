---
summary: 提供 engram 知识库在 Obsidian（桌面端与移动端）中的推荐配置、便携链接设置与 Quick Capture 工作流。
read_when:
  - 首次用 Obsidian 打开或配置 engram 知识库
  - 配置 Obsidian 便携 Markdown 链接、移动端 Quick Capture 或日常手写笔记流程
---

# Obsidian 使用与配置建议

> 面向零插件的日常浏览与随手记，不改变任何仓库约定，也不要求安装特定社区插件。

## 1. 便携链接设置（桌面端与移动端）

`engram init --obsidian` 会自动写入以下 `.obsidian/app.json` 默认项；若在既有知识库中手动开启，请进入 Obsidian **Settings → Files & links**：

- **Use `[[Wikilinks]]`** → 关闭（对应 `"useMarkdownLinks": true`）
- **New link format** → `Relative path to file`（对应 `"newLinkFormat": "relative"`）
- **Automatically update internal links** → 开启（对应 `"alwaysUpdateLinks": true`）
- **Deleted files** → 推荐 `Move to Obsidian trash (.trash folder)`（对应 `"trashOption": "local"`）

Obsidian 原生支持标准相对 Markdown 链接的补全与重命名自动更新，同时兼容 VS Code、GitHub、本地 Markdown 阅读器与跨 Harness Agent。

## 2. 随手记与移动端 Quick Capture

- 将手机端 Quick Capture、每日随想、剪藏或未整理草稿默认写入 **`00-inbox/captures/`**。
- `00-inbox/captures/` 是硬隔离私人区：`engram` 与所有 Agent 默认不扫描、不列举、不读取该目录（除非你明确点名某个具体文件）。
- 零心理负担随手写：不需要遵守 ASCII 文件名、YAML 或 `read_when` 契约；哪天某条想法值得长期跨工具复用，再手动移出或让助手整理进 `10-me/`、`20-env/`、`30-craft/` 或 `40-projects/<slug>/`。

## 3. 日常浏览与人工编辑

- 从根 `INDEX.md` 或四个域目录 `INDEX.md` 进入（条目排在最前，槽位与维护提示退到页尾）。
- 手工修改 `INDEX.md` 时把说明写在 `<!-- engram:index:start/end -->` 区块之外，CLI 会逐字节保留你的正文、换行与备注。
- 在 Obsidian 中手动新增或改名正式笔记后，可运行 `engram index && engram check --strict` 同步索引与检查断链；若重命名了角色目录（如 `20-env`），需同步更新 `engram.toml` 的 `[roles]`。
- 正文里的相对 Markdown 链接只用于 Obsidian Graph View 与人工串联发现，不会触发 AI 递归读取整个知识库。

## 4. 刻意暂缓与明确不做

- **先用 1–3 个月再按真实痛点补齐**（笔记量超过 ~40 篇后再评估）：超规模 L1 分组截断与 `engram search`、易变条目的可选 `verified_at` 过期提醒、可选会话生命周期钩子（`SessionEnd`/`PreCompact`），以及更契合移动端与 Obsidian **Bases** 的排版与显式属性支持。
- **明确非目标**：常驻后台 daemon / 后台自动 Dreaming 改写全局记忆、向量数据库或专有存储、为凑数强制先写 `atoms`、按时间自动删记忆或自动晋升全局偏好、强绑 Obsidian 社区插件。
