---
summary: 说明 engram 从预编译包或源码安装、多 Harness 挂载 Skill、多机同步、升级卸载与排障步骤。
read_when:
  - 首次在 macOS、Linux 或 Windows 本机安装或升级 engram
  - 将 skills/engram 挂载到多个 AI Coding Harness 或配置多机同步
  - 排查 engram doctor、PATH 或退出码 2/3/4 问题
---

# 安装与多机配置指南

> 面向首次自用安装的人类用户与受托执行安装的 AI Coding Agent。若只需快速上手流程，见仓库根目录 `README.md`。

## 1. 获取并安装 `engram` 二进制

### 方式 A：GitHub Releases 预编译包（推荐）

从 `AMindFlow/engram` Releases 页面下载对应版本的归档与 `.sha256` 校验文件（当前 `v0.1.0` 提供 macOS Apple Silicon `aarch64-apple-darwin` 包）：

```sh
shasum -a 256 -c engram-v0.1.0-aarch64-apple-darwin.tar.gz.sha256
tar -xzf engram-v0.1.0-aarch64-apple-darwin.tar.gz
mkdir -p ~/.local/bin
install -m 755 engram ~/.local/bin/engram
```

### 方式 B：从源码构建（全平台，需 Rust >= 1.85，匹配 `Cargo.lock` 锁定依赖）

```sh
git clone https://github.com/AMindFlow/engram.git
cd engram
cargo build --release
mkdir -p ~/.local/bin
install -m 755 target/release/engram ~/.local/bin/engram
```

- **确认 `PATH`**：在 `~/.zshrc` 或 `~/.bashrc` 中确保包含 `export PATH="$HOME/.local/bin:$PATH"`，然后重新加载终端并运行 `engram --version`（应输出 `engram 0.1.0`）。
- **Windows**：使用 `cargo build --release` 生成 `target\release\engram.exe`，放入用户自定义 bin 目录并加入用户 `PATH`。

## 2. 挂载伴生 Skill 到各 Harness

通用 Skill 位于仓库内 `skills/engram/`（含 `SKILL.md`）。默认推荐放在 `~/.agents/skills/engram`：

```sh
mkdir -p ~/.agents/skills
# 若保留了源码仓库（便于随 git pull 自动同步）：
ln -sfn "/absolute/path/to/engram/skills/engram" ~/.agents/skills/engram
# 若使用 Release 解压包（无源码仓库）：
cp -R skills/engram ~/.agents/skills/engram
```

- 支持 `~/.agents/skills/` 的 Harness（如 AGY 等）可直接识别。
- 若你使用的 Harness（如特定版本的 Codex CLI 或 Claude Code）仅扫描自身目录，可额外建立软链：
  ```sh
  mkdir -p ~/.codex/skills && ln -sfn ~/.agents/skills/engram ~/.codex/skills/engram
  # 或 Claude Code:
  mkdir -p ~/.claude/skills && ln -sfn ~/.agents/skills/engram ~/.claude/skills/engram
  ```

### 验证新会话能否主动使用

在已绑定的项目里新开会话，直接安排一项小改动，不提技能名称。查看第一次改文件之前是否读取了 `SKILL.md`、执行了 `engram context` 并命中目标项目。再核对交付物是否遵循仅在个人笔记中记录的约定。没有新增长期信息时，知识库应保持不变。

- `doctor` 能找到安装目录，只能说明本机安装可见。若宿主显示了简介却读不到技能，检查软链实际指向的文件及本次会话的读取权限，尤其是非交互运行时。无需把整个知识库加入工作区。
- 若宿主只展示名称和路径，简介里的触发条件可能不可见。仅在实测仍漏触发时，可在宿主的个人指令中补一句「处理软件项目时，除非要求隔离或禁用个人上下文，按 engram 技能开始和收尾。」无需改各项目的 `AGENTS.md`。没有技能发现机制时，个人指令中可直接给出已安装的 `SKILL.md` 路径。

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

- **升级**：
  ```sh
  cd /path/to/engram && git pull && cargo build --release
  install -m 755 target/release/engram ~/.local/bin/engram
  engram index && engram check --strict
  ```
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
