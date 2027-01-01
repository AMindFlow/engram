---
summary: 说明 engram 安装、技能挂载、Codex 个人指令检查、多机同步与升级排障。
read_when:
  - 首次在 macOS、Linux 或 Windows 本机安装或升级 engram
  - 将 skills/engram 挂载到多个 AI Coding Harness 或配置多机同步
  - 为 Codex 安装技能、核对个人启动规则或排查新会话漏触发
  - 排查 engram doctor、PATH 或退出码 2/3/4 问题
---

# 安装与多机配置指南

## 1. 获取并安装 `engram` 二进制

### 方式 A：GitHub Releases 预编译包（推荐）

从 [v0.1.1 Release](https://github.com/AMindFlow/engram/releases/tag/v0.1.1) 下载 macOS Apple Silicon 预编译包与同名 `.sha256` 文件。在单独的空目录校验并解压。包内的 `engram` 是可执行文件，技能在 `skills/engram/`。完成第 1 步后继续第 2 步。

```sh
shasum -a 256 -c engram-v0.1.1-aarch64-apple-darwin.tar.gz.sha256 &&
  tar -xzf engram-v0.1.1-aarch64-apple-darwin.tar.gz &&
  mkdir -p ~/.local/bin && install -m 755 engram ~/.local/bin/engram
```

### 方式 B：从源码构建（全平台，需 Rust >= 1.85，匹配 `Cargo.lock` 锁定依赖）

```sh
git clone --branch v0.1.1 https://github.com/AMindFlow/engram.git &&
  cd engram && cargo build --release --locked &&
  mkdir -p ~/.local/bin && install -m 755 target/release/engram ~/.local/bin/engram
```

- **确认 `PATH`**：在 `~/.zshrc` 或 `~/.bashrc` 中确保包含 `export PATH="$HOME/.local/bin:$PATH"`，然后重新加载终端并运行 `engram --version`（应输出 `engram 0.1.1`）。
- **Windows**：使用 `cargo build --release` 生成 `target\release\engram.exe`，放入用户自定义 bin 目录并加入用户 `PATH`。

## 2. 挂载伴生 Skill 到各 Harness

安装 Agent 先单独读来源目录的 `SKILL.md`，再检查目标是否已存在，包括软链。已有同版就复用。以下命令只在目标不存在时安装。已有旧版时见[升级说明](#5-升级与安全卸载)。

**从发布包复制**。预编译包已内含技能，在解压根目录执行 `cd skills`。若仅更新技能，可继续用 `v0.1.0` CLI，单独下载同一 Release 的技能 ZIP 和校验文件，在另一个空目录执行以下两行。

```sh
shasum -a 256 -c engram-skill-v0.1.1.zip.sha256 &&
  unzip engram-skill-v0.1.1.zip
```

两条路径现在都能看到 `engram/SKILL.md`。执行以下复制命令，安装完成后即可移走解压目录。

```sh
dest="$HOME/.agents/skills/engram"
if [ -f "$PWD/engram/SKILL.md" ] && [ ! -e "$dest" ] && [ ! -L "$dest" ]; then
  mkdir -p "$HOME/.agents/skills" && cp -R "$PWD/engram" "$dest"
fi
```

**保留源码时**，跳过上述复制步骤，从仓库根目录挂载。不要链接到临时解压目录。

```sh
dest="$HOME/.agents/skills/engram"
if [ -f "$PWD/skills/engram/SKILL.md" ] && [ ! -e "$dest" ] && [ ! -L "$dest" ]; then
  mkdir -p "$HOME/.agents/skills" && ln -s "$PWD/skills/engram" "$dest"
fi
```

- 支持 `~/.agents/skills/` 的 Harness（如 AGY 等）可直接识别。
- 只有宿主不扫描通用目录时，才在对应的专用目录挂载一次。以下以 Codex 为例。若安装给 Claude Code，将 `host_dir` 设为 `"$HOME/.claude"`。
  ```sh
  host_dir="${CODEX_HOME:-$HOME/.codex}"
  dest="$host_dir/skills/engram"
  if [ -f "$HOME/.agents/skills/engram/SKILL.md" ] && [ ! -e "$dest" ] && [ ! -L "$dest" ]; then
    mkdir -p "$host_dir/skills" && ln -s "$HOME/.agents/skills/engram" "$dest"
  fi
  ```

### Codex 安装检查

**目标包含 Codex 时，安装 Agent 在挂载后执行一次**，包括独立技能包、换机、重挂和升级。只给其他宿主安装或日常编码时跳过。仅复制文件的安装器不会执行包内说明，可让负责安装的 Agent 读取 [SKILL.md 的 Codex setup](../../skills/engram/SKILL.md#codex-setup) 完成检查。

部分 Codex Desktop 会话只展示技能名和路径，模型选技能前看不到 `description` 中的触发条件。本机四道同题中，原配置有两题在修改前加载，增加一句个人指令后四题均加载。其他版本可能展示简介，新机器不必等到漏触发才提示。

1. **只读核对。** 只看目标用户的 `CODEX_HOME`，未设置时才看 `~/.codex`。非空白的 `AGENTS.override.md` 优先于同目录的 `AGENTS.md`。只核对相关指令，不回显私人内容。不要改项目或知识库的 `AGENTS.md` 来设置 Codex。
2. **按含义去重。** 生效规则已有相同或等效约定时，跳过添加建议，语言、标点和列表格式可以不同。若已有规则被覆盖、只覆盖部分场景、明确限制使用，或无权读取，请人类核对生效文件，不叠加新规则。
3. **确实缺少时提醒一次。** 在安装结果里说明简介可能不可见，列出实际个人文件路径和下面这一行，供人类自行决定是否添加。已有文件保留原文，缺文件时也由人类决定是否创建。安装 Agent 不创建、改写或追加个人指令，不用重定向覆盖文件。多宿主和多个安装入口合并为一次提示。

```md
- For software project work, use the `engram` skill at the start and wrap-up unless personal context is disallowed.
```

### 验证新会话能否主动使用

在已绑定的项目里新开会话，直接安排一项小改动，不提技能名称。查看第一次改文件之前是否读取了 `SKILL.md`、执行了 `engram context` 并命中目标项目。再核对交付物是否遵循仅在个人笔记中记录的约定。没有新增长期信息时，知识库应保持不变。

- `doctor` 能找到安装目录，只能说明本机安装可见。若宿主显示了简介却读不到技能，检查软链实际指向的文件及本次会话的读取权限，尤其是非交互运行时。无需把整个知识库加入工作区。
- 若人类选择添加个人指令，另开会话复测。明确要求隔离时应跳过个人上下文。仍漏触发时先检查生效文件和指令冲突，不要再加一份。
- 宿主没有技能发现机制时，可在任务中直接提供已安装的 `SKILL.md` 路径。

## 3. 初始化知识库与本机配置

1. **先确认两项信息再写个人内容**：知识库路径（本地或同步盘内）与全局文档语言（`简体中文` / `English`）。
2. **初始化**：
   ```sh
   engram init --target "/path/to/your/vault" --lang "简体中文" --obsidian
   ```
   - 非空目录加 `--allow-nonempty`（不会覆盖既有文件）。
   - 若暂不确定语言，可省略 `--lang`（默认写入 `TBD`，写首条全局笔记前再确认）。
3. **本机专属配置 `~/.config/engram/config.toml`**（永远放在同步盘之外）：
   ```toml
   host = "mac-studio"
   default_vault = "main"

   [vaults]
   main = "/path/to/your/vault"

   # 可选：声明本机真实存在的能力与只读健康探针
   [capabilities.cap-local-machine]
   description = "Apple Silicon 开发机"
   host = "mac-studio"
   probe = "uname -m"
   ```
   - 也可通过环境变量 `ENGRAM_CONFIG` / `ENGRAM_VAULT` 或参数 `--config` / `--vault` 临时覆盖（适合测试隔离）。

## 4. 多设备同步最佳实践

- **知识库本身**可放在任意同步目录（Google Drive、iCloud、Syncthing 等），也可纯本地使用；**切勿**在知识库根目录执行 `git init`，避免 `.git` 锁文件与同步盘冲突。
- **每台设备单独维护** `~/.config/engram/config.toml`：
  - 只需把 `default_vault` 指向该设备上的本地路径，并在 `[capabilities.<id>]` 填写该设备实际具备的工具与探针。
  - 纯文档能力（`requires_local: false`）在未绑定的设备上会标为 `PORTABLE_ONLY`，不会阻塞工作；真正依赖本机的能力（`requires_local: true`）在传入 `--strict-caps` 时缺失绑定会按退出码 `4` 拦停，执行健康探针并拦停失败还需同时传入 `--probe`（例如 `engram context --probe --strict-caps` 或 `engram doctor --probe --strict-caps`），防止 Agent 瞎猜环境。

## 5. 升级与安全卸载

- **从源码升级到指定版本**。在保留的干净源码仓库中获取标签并构建。使用预编译包时按第 1 节操作。
  ```sh
  git fetch origin tag v0.1.1 && git switch --detach v0.1.1 &&
    cargo build --release --locked &&
    install -m 755 target/release/engram ~/.local/bin/engram
  ```
- **完整升级和仅升级技能**都要确认挂载指向新版。软链只调整已确认属于 engram 的链接。对复制安装的旧版，先核对并备份旧目录，保留用户修改，再将旧目录移出技能扫描路径，按第 2 节复制并核对 `SKILL.md`。目标包含 Codex 时复用[安装检查](#codex-安装检查)，同一次安装不重复提示。升级后运行 `engram doctor` 和 `engram check --strict`。
- **卸载（不触碰你的知识库数据）**：删除 `~/.local/bin/engram`、`~/.agents/skills/engram`（及其他手动创建的软链）和 `~/.config/engram/config.toml`；你的 Markdown 知识库仍完全保留，可用 Obsidian 直接打开。

## 6. 常见排障

| 现象 / 退出码 | 原因与处理 |
| :--- | :--- |
| `cannot resolve vault`（退出码 `2`） | 未配置 `~/.config/engram/config.toml` 或路径拼写错误；补全 `default_vault` 或显式传 `--vault`。 |
| `doctor` 显示 `skill: missing` | `~/.agents/skills/engram/SKILL.md` 不存在；按第 2 节重新软链或复制。 |
| `global doc language: UNCONFIGURED` | 根 `AGENTS.md` 中仍为 `TBD`；与用户确认语言后替换该行并运行 `engram index`。 |
| `INDEX.md is out of sync` | 手动增删/改名了正式笔记；运行 `engram index && engram check --strict`。 |
| 退出码 `3`（`MISSING_REQUIRED_RECORD`） | `--require` 指定的记录未被加载或未被覆盖；检查作用域与 `engram inbox` / 归属文档。 |
| 退出码 `4`（`UNRESOLVED_CAPABILITY` / `PROBE_FAILED`） | `--strict-caps` 下本机缺少绑定或探针失败；在本机 `config.toml` 补齐绑定或排查探针命令。 |
