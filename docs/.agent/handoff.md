---
summary: 记录 engram v0.1.1 的技能发现、安装和发布核验入口，供观察期后续维护接手。
read_when:
  - 接手 engram v0.1.x 维护、核对技能交付或排查新会话漏触发
---

# 跨会话交接文档

## 基线信息

- 目标分支 `main`，来源 `fix/skill-discovery`，工作提交 `d906294`，发布基线 `v0.1.0`。
- [Issue #3](https://github.com/AMindFlow/engram/issues/3) 对应 [REQ-07](../specs/official/skill-routing.md)。合入状态见关联 PR，发布状态以 [GitHub Releases](https://github.com/AMindFlow/engram/releases) 和标签为准。
- 手工提炼（无可手动调用的原生 compact），已核对基线并脱敏。2027-01-02 更新。

## 即时接手

- `v0.1.1` 更新伴生技能、[安装流程](../../README.md)和[安装检查](../project/install-guide.md#codex-安装检查)。CLI 命令与知识库格式保持不变。独立 ZIP 和 Apple Silicon 预编译包的技能正文应与标签一致。
- 五轮 AGY 试用中，末轮 20 个允许读取的项目新会话都在动手或答复前加载。Codex Desktop 本机四道同题中，默认条件下两题加载，加入一行个人指令后四题加载。分组结果仅适用于当次条件。
- 安装 Agent 只读检查目标账户的生效文件，决定是否添加的人是用户。已用合成用户复验新装提醒和复装去重。不要把提醒改成自动写入或在项目内添加启动指令。
- 继续观察时查[当前状态](../project/current-state.md)，按[复验步骤](../specs/official/skill-routing.md#用-demo-项目复查技能)隔离合成库。检查首次改动前的调用、目标目录、交付物与记录范围，另测明确隔离及没有长期信息的任务。
- 发布检查使用 `cargo test --offline --locked`、`cargo build --release --offline --locked` 和 `managit check --root .`。从发布页回下载两个包，核对校验值，并在临时用户下移走解压目录后重测 `engram doctor` 与 `engram check --strict`。

## 未决风险与阻塞

- 技能简介是否可见取决于宿主和版本。单纯解压不会执行安装提醒。AGY 个别收尾仍可能多记实现细节。
- 预编译包面向 macOS Apple Silicon。其他平台按[安装指南](../project/install-guide.md)从源码构建。
