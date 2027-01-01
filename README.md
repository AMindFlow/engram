# engram

**Zero-runtime cross-harness personal memory CLI and portable Agent Skill over an Obsidian-compatible Markdown vault.**

在 Codex、AGY、Claude Code、pi agent、dsh 等多个 AI Coding Harness 之间切换时，不用再重复描述你的偏好、踩坑经验和本机环境。`engram` 把个人记忆保存为一个你随时能用 Obsidian 打开和编辑的纯 Markdown 目录：同步方式无关（纯本地、Google Drive、iCloud、Syncthing 均可），与任何代码仓及其治理工具彻底解耦。

- **当前版本** [`v0.1.1`](https://github.com/AMindFlow/engram/releases/tag/v0.1.1)（MIT License）
- **形态**：单个静态 Rust 二进制（零运行时依赖）+ 通用 `skills/engram/SKILL.md`
- **关键文档**：[详细安装与多机排障指南](docs/project/install-guide.md) · [Obsidian 使用与配置建议](docs/project/obsidian-setup.md) · [Vault Schema](docs/specs/official/vault-schema.md) · [CLI Protocol](docs/specs/official/cli-protocol.md) · [架构图解 ELI5](docs/architecture-eli5.html) · [CHANGELOG](CHANGELOG.md)

---

## 给 AI Agent 的一键安装与初始化流程 (Agent-Driven Setup)

把本仓库交给本机 AI Coding Agent 时，完整安装按以下 7 步执行。**只安装或升级技能时，直接执行第 2 步，包含适用的 Codex 检查。**

已有 `v0.1.0` CLI 的用户可以只下载 [独立技能包](https://github.com/AMindFlow/engram/releases/download/v0.1.1/engram-skill-v0.1.1.zip) 和 [校验文件](https://github.com/AMindFlow/engram/releases/download/v0.1.1/engram-skill-v0.1.1.zip.sha256)。校验并解压后可把这句话交给安装 Agent。

> 请先单独读解压目录里的 `engram/SKILL.md`，再按包内说明把这份技能安装给 Codex，告诉我还有什么需要自己处理。

1. **安装 `engram` 二进制到 `PATH`（默认 `~/.local/bin/engram`）**
   - **优先下载 Release 预编译包**（如匹配当前平台，例如 Apple Silicon macOS）：
     ```sh
     # 将 v0.1.1 压缩包与 .sha256 放到单独的空目录，在该目录校验和解压
     shasum -a 256 -c engram-v0.1.1-aarch64-apple-darwin.tar.gz.sha256 &&
       tar -xzf engram-v0.1.1-aarch64-apple-darwin.tar.gz &&
       mkdir -p ~/.local/bin && install -m 755 engram ~/.local/bin/engram
     ```
   - **或从源码编译**（需要 Rust >= 1.85，匹配 `Cargo.lock` 锁定依赖）：
     ```sh
     cargo build --release
     mkdir -p ~/.local/bin && install -m 755 target/release/engram ~/.local/bin/engram
     ```
   - 确认 `~/.local/bin` 在 `PATH` 中，并执行 `engram --version` 核对输出为 `engram 0.1.1`。

2. **挂载通用 Skill**
   - 先读待安装的 `SKILL.md`，再检查目标 `~/.agents/skills/engram`。已有同版就复用。已有其他目录、文件或软链时先核对，避免覆盖或嵌套复制。
   - **预编译包**复制 `skills/engram/`，**独立 ZIP** 复制 `engram/`。将含 `SKILL.md` 的整个目录复制到尚不存在的目标。解压目录之后可以移走。
   - **保留源码**时可将目标软链到仓库的 `skills/engram/`。具体复制、挂载与升级命令见[安装指南](docs/project/install-guide.md#2-挂载伴生-skill-到各-harness)。
   - **目标包含 Codex 时，挂载后按 [Codex 安装检查](skills/engram/SKILL.md#codex-setup) 只读核对目标用户的个人指令**（`CODEX_HOME` 下，默认 `~/.codex/AGENTS.md`）。部分版本只展示技能名和路径。若缺少规则，交付时向人类展示一次可选的单行提示。已有等效规则就跳过，冲突或无法判断就请人核对。安装 Agent 不创建、追加或改写个人指令文件。

3. **写入任何个人数据前，必须先向用户确认 2 件事（禁止代猜）**
   - **知识库目录路径与名称**（例如 `~/my-vault`、或某个同步盘下的目录 `~/Google Drive/Mirrors/my-vault`）。
   - **全局个人笔记语言**（`global_doc_language`，例如 `简体中文` 或 `English`；根 `AGENTS.md` 始终保持英文）。

4. **初始化知识库（绝不覆盖既有文件）**
   ```sh
   engram init --target "<vault-path>" --lang "<agreed-lang>" --obsidian
   ```
   - 若目标目录非空（例如已有 Obsidian 笔记），追加 `--allow-nonempty`。
   - 该命令会创建 9 个角色目录、`engram.toml`、根与 4 个域目录 `INDEX.md`、`AGENTS.md` / `CLAUDE.md` / `GEMINI.md`，以及 `.obsidian/app.json`（开启标准相对 Markdown 链接）。

5. **创建本机专属配置 `~/.config/engram/config.toml`（永不放进同步盘）**
   ```sh
   mkdir -p ~/.config/engram
   ```
   ```toml
   host = "my-machine"
   default_vault = "main"

   [vaults]
   main = "/absolute/path/to/your/vault"

   # 可选：仅记录本机非敏感能力与只读健康探针
   # [capabilities.cap-local-machine]
   # description = "主力开发机"
   # host = "my-machine"
   # probe = "uname -m"
   ```
   - 严禁把密钥或私人连接凭证写入知识库；本机配置若含 `secret`/`token`/`password`/`api_key`/`credential`/`private_key`/`auth` 键，输出时会自动脱敏。

6. **端到端自检**
   ```sh
   engram doctor
   engram check --strict
   ```
   - 通过标准：`skill (~/.agents/skills/engram/SKILL.md): installed`、`global doc language` 已显示约定语言、`vault check: 0 error(s), 0 warning(s)`。
   - `doctor` 的 `skill` 项只检查通用目录中的技能文件。要验证主动触发，请按[新会话验证步骤](docs/project/install-guide.md#验证新会话能否主动使用)另测，不重复发送第 2 步的提醒。

7. **可选：绑定第一个代码仓库**
   - 先单独向用户确认**该代码仓自身文档语言**（不要默认沿用个人笔记语言），再运行：
     ```sh
     engram bind <slug> --cwd /path/to/repo --type repo --doc-lang "<repo-lang>" --summary "<简短项目标题>"
     ```
   - `bind` 只在个人知识库的 `40-projects/<slug>/` 写入被动 overlay，**绝不修改目标代码仓库**。
   - 如需在 Obsidian 桌面/移动端使用，参照 [Obsidian 使用与配置建议](docs/project/obsidian-setup.md)（零插件，Quick Capture 建议指向 `00-inbox/captures/`）。

---

## 核心目录与设计速览

```text
<vault>/
├── AGENTS.md / CLAUDE.md / GEMINI.md   # 规则入口与全局语言约定（根目录不 git init）
├── engram.toml                         # 角色映射与软预算配置
├── INDEX.md                            # 总导航（仅人工浏览，不自动注入上下文）
├── 00-inbox/
│   ├── atoms/                          # 弱信号暂存与跨工具交接卡片（obs-...）
│   └── captures/                       # 私人随手记硬隔离区（CLI 与 Agent 默认绝不扫描）
├── 10-me/                              # CORE.md + taste-*.md / habits-*.md
├── 20-env/                             # local-machine.md / toolchains.md / remote-hosts.md
├── 30-craft/                           # 经验证的跨项目踩坑与排障经验
├── 40-projects/<slug>/                 # README.md + 按需拆 decisions.md / verification.md
├── 50-workbench/                       # 进行中的草稿与简报
├── 90-archive/                         # 归档区（跳过索引）
└── 99-assets/                          # 视觉参考图等资产
```

- **混合 L0/L1 按需装配**：`engram context` 默认只加载 `CORE.md`、命中项目 `README.md`、`requires_cap` 与受限活跃原子卡（L0），其余文档在 L1 `Available to Read` 展示 `path`、`summary` 与 `read_when` 供 Agent 按需打开。
- **全局提升边界**：单项目纠偏默认留在 `40-projects/<slug>/`；未经主人明确确认跨项目适用，禁止写入 `10-me/` 或 `20-env/`。

## 常用子命令与退出码

| 子命令 | 用途 |
| :--- | :--- |
| `engram init` | 初始化 9 角色目录、`INDEX.md`、桥接文件与可选 `.obsidian/app.json` |
| `engram context` | 按 `--cwd`/`--project`、`--facets`、`--require`、`--probe --strict-caps` 装配 L0/L1 上下文 |
| `engram capture` | 记录弱信号或跨工具交接原子卡（过隐私/密钥门禁并打印 `engram-ref:`） |
| `engram inbox` | 只读查看待蒸馏原子簇与缺失文档的本机能力 |
| `engram new` | 创建策展文档（`core` 可省 slug；`taste`/`capability`/`craft`/`note` 必填 `--read-when`） |
| `engram merge` | 无损追加到已有活跃策展文档并同步索引 |
| `engram bind` | 被动绑定代码仓/基础设施到 `40-projects/<slug>/README.md`（不碰目标仓库） |
| `engram index` | 同步所有受管 `INDEX.md`（条目在前、维护提示在后，保留区块外人工字节） |
| `engram check --strict` | 体检目录、frontmatter、`read_when`、`summary <= 100`、断链、密钥与索引漂移 |
| `engram doctor [--probe]` | 自检本机配置、Skill 挂载、未绑定本机能力与可选只读探针 |

退出码：`0` 成功 · `1` 校验/安全门禁拦截 · `2` 参数或配置错误 · `3` 缺 `--require` 必需记录 · `4` `--strict-caps` 下本机能力缺失或探针失败（`3` 优先于 `4`）。

## 开发与测试

```sh
cargo test --offline
cargo build --release --offline
```

`tests/` 完全基于临时合成 Fixture 运行，不依赖任何真实个人目录。

## License

[MIT](LICENSE)
