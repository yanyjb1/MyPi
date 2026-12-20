# MyPi

轻量、低内存、多端共享的 Rust 编码代理（Coding Agent）——单二进制打包后台会话服务、原生终端界面（TUI）、HTTP/WebSocket 桥接层与 100% 原生零框架 WebUI。

[English](README.en.md) · [DIY 定制指南](DIY.md) · [性能压测说明](src/bench/README.md) · [源码地图](MAP.md)

![Rust 1.85+](https://img.shields.io/badge/rust-1.85%2B-orange)
![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-blue)
![Platform: Linux | Windows | macOS](https://img.shields.io/badge/platform-Linux%20%7C%20Windows%20%7C%20macOS-lightgrey)

![MyPi TUI 对话演示](https://raw.githubusercontent.com/yanyjb1/MyPi/assets/assets/random_demo.png)

<details>
<summary>更多界面截图（工具调用与启动主界面）</summary>

![MyPi 代码检索与工具卡片](https://raw.githubusercontent.com/yanyjb1/MyPi/assets/assets/grep_full.png)

![MyPi 启动主界面](https://raw.githubusercontent.com/yanyjb1/MyPi/assets/assets/empty_tui.png)

</details>

## 快速开始

### 1. 安装

> Windows 平台前置要求：为了减少语法错误，MyPi 在 Windows 上仅支持 [PowerShell 7+](https://github.com/powershell/powershell)（`pwsh.exe`，不支持系统自带的旧版 Windows PowerShell 5.1）或 [niubash](https://github.com/unixwin/niubash)（`niu.exe`，Rust 生态的 Shell）。由于默认 Profile 启用了 `shell` 工具，如果未安装上述任一 Shell 并加入 `PATH`，默认配置下将无法启动。

#### 下载预编译二进制

推荐直接从 [GitHub Releases（Latest）](https://github.com/yanyjb1/MyPi/releases/latest) 下载对应平台的预编译单文件二进制（Linux / Windows / macOS），放入 `PATH` 即可运行，无需安装任何运行时依赖。

#### 从源码构建

需要 Rust 1.85 及以上（edition 2024）：

```sh
# 默认构建（含浏览器工具族）
cargo build --release

# 精简构建（不含浏览器控制）
cargo build --release --no-default-features

# 发布配置（全量 LTO + strip，产物体积最小）
cargo build --profile dist
```

可选 Feature：

- `browser`（默认开启）：有头浏览器调试客户端（BiDi / CDP）与网页提纯工具。
- `figures_in_tui`（默认关闭）：终端内看图页（`/figures`，支持 Kitty / Sixel / iTerm2 / 半块字符协议）。

### 2. 配置模型

MyPi 采用显式配置，不会猜测隐藏密钥。首次运行会在配置目录生成模板文件，请编辑其中的 `models.yml` 填入你自己的接口与密钥：

- Linux：`~/.config/mypi/models.yml`
- macOS：`~/.config/mypi/models.yml`
- Windows：`%APPDATA%\mypi\models.yml`

最小可用示例：

```yaml
providers:
  DS:
    baseUrl: https://api.deepseek.com/v1
    protocol: openai-deepseek
    apiKey: ${DEEPSEEK_API_KEY}
    authHeader: true
    models:
        - id: deepseek-flash
          name: DSV4.1F1214
          contextWindow: 1048576
          maxOutputTokens: 393216
          reasoningEfforts: [low, high, max]
          vision: true
          cost:
              input: 1
              output: 4
              cacheRead: 0.02
              cacheWrite: 0.0
```

- `protocol` 支持 `openai-completion`和 `openai-deepseek`。
- `apiKey` 支持明文或 `${ENV_VAR}` 环境变量展开；本地无鉴权网关可设置 `authHeader: false`。
- `contextWindow` 与 `maxOutputTokens` 为必填项。

如需固定默认模型和界面语言，可在同目录创建 `config.yaml`：

```yaml
config:
  ui:
    lang: zh
  server:
    api:
      defaultModel: "DS:deepseek-flash"
```

### 3. 启动

```sh
mypi # 打开原生终端界面（若后台服务未启动会自动拉起）

mypi --bridge # 启动本地 WebUI 与多端桥接服务（默认 http://127.0.0.1:8737，端口可自定义）
```

## 匠心独运

> 蒸！还能蒸！

### 极致轻量
全同步运行时告别tokio，单二进制体积<30MiB，单 TUI 常驻约 11 MB，空闲 CPU 0.00%。详见[性能实测](#性能实测)

### 先天并发圣体
终端 TUI、浏览器 WebUI、Telegram、微信和自动化监工脚本共享同一个后台服务与 SQLite 数据库，多开毫无压力。

### 先天DIY圣体
绝大多数定制无需重新编译。内置 `diy-mypi` Skill，直接在 MyPi 里说“帮我换个主题 / 改个 WebUI 配色 / 改一下自动重试间隔”，代理就会帮你改好，重启即刻生效；你也可以自己阅读[DIY.md](DIY.md)

### 真分支回退与零拷贝历史
回退与压缩共享底层不可变数据块，开启分支保留后可在历史树中自由分叉、对比与穿梭，不重复存储。（且支持导入DeepSeek网页端对话）

### 面向代码设计的工具链
`read` / `grep` / `splice/edit` / `write` 协同（先读后改、行首锚点、批内事务），内置静态语法解析器以兼顾性能和准确性。
高度可定制化的`shell`命令审批。

### 可控有头浏览器
接入本地浏览器（BiDi / CDP），复用真实登录态、遇到验证码可由真人接手，内置 29 套站点提纯规则（可自定义）把网页压成干净 Markdown。

### 开放的http桥

提供标准 HTTP/WebSocket 接口，自带原生WebUI，轻松接入第三方客户端与自动化脚本。

### 多智能体编排（实验性功能）

通过*.orchestrator.yml文件定义你的角色、并发数、重复次数、状态机、matrix、无痕探针

```sh
mypi conduct target.orchestrator.yml
mypi conduct target.orchestrator.yml --web # 启动网页观战台
mypi conduct target.orchestrator.yml --web --resume # 断点续跑
```

即刻开始多智能体推演！

## 日常使用

### CLI参数

```sh
mypi                          # 在当前目录启动原生 TUI
mypi --resume                 # 打开会话恢复列表（按 Tab 切换当前目录 / 本机全部目录）
mypi attach <id>              # 直接附着到指定编号的历史会话
mypi --model <provider:id>    # 仅本次启动临时覆盖模型
mypi --bridge                 # 启动本地 WebUI 与外部机器人桥接服务（加 --lan 允许局域网访问）
mypi --server                 # 单独运行无头后台服务（最后一个前端断开后自动退出）
mypi --bench --quick          # 在隔离临时目录运行快速性能回归压测
```

### TUI 常用斜杠命令与快捷键

常用斜杠命令：

```sh
/resume                       # 切换或恢复历史会话
/switch <provider:model>      # 会话中热切换模型
/compact [保留字数] [重点]    # 手动压缩上下文
/profile <name>               # 切换角色配置（提示词、工具白名单等）
/effort <level>               # 调整推理思考强度
/hub                          # 查看并切换子代理会话
/skills <name>                # 启用内置或自定义 Skill
/memo                         # 查看或记录会话备忘
/new                          # 新建会话
/q                            # 退出当前客户端
```

常用快捷键：

- 双击 `Esc`：打开会话历史树（可回退、分叉与检索）；生成中单击 `Esc` 中断输出
- `Ctrl+T`：折叠或展开思考过程
- `Ctrl+O`：折叠或展开工具调用卡片
- `Ctrl+Up` / `Ctrl+Down`：按消息块上下跳转
- `Ctrl+PageUp` / `Ctrl+PageDown`：跳到历史顶部 / 底部

## 自由定制与多端生态

你不需要通读文档才能定制 MyPi——启动后直接输入 `/skills diy-mypi` 或直接告诉代理你想改什么（例如添加新模型、切换 8 套内置语法高亮主题、热改原生 WebUI 样式、写新的 Profile 或机器人适配器），内置的 `diy-mypi` Skill 会按项目规范帮你完成修改。

更多开箱即用的扩展能力：

- 热改 WebUI：`mypi --bridge` 首次启动会把原生 HTML/CSS/JS 释放到配置目录 `webui/`，改完刷新浏览器即生效，零打包步骤。
- 外部适配器：`adapters/` 目录自带零重型依赖的 Python 实战样板（Telegram、微信、多代理监工 CLI、夸克网盘 CLI），可由 `adapters.yml` 统一托管启停。
- 历史导入：`scripts/import_deepseek.py` 支持把 DeepSeek 网页端导出的多分支对话无损导入 MyPi 数据库。

完整配置项、四层覆盖机制与源码二开说明见 [DIY.md](DIY.md) 与 [MAP.md](MAP.md)。

## 性能实测

跨平台（Linux / Windows / macOS，含 x86_64 / arm64 / i686）性能数据由 GitHub Actions 自动构建的二进制运行 `mypi --bench --quick` 实测汇总，见 [BENCHMARK.md](https://github.com/yanyjb1/MyPi/blob/bench/BENCHMARK.md)。

你可以随时运行 `mypi --bench --quick` 测试本应用在目标机器上的性能。

## 学术引用与复现打包

如果你在论文或研究中使用了本项目的编排引擎（`mypi conduct`）进行多智能体推演，请结合 [CITATION.cff](CITATION.cff) 引用并注明实验对应的 commit hash；复现包目录结构、脱敏要求与预编译发行版用法见 [docs/REPLICATION.md](docs/REPLICATION.md)。

## 许可证

MyPi 基于 Apache License 2.0 开源，详见 [LICENSE](LICENSE)。第三方依赖许可声明可运行 `mypi --licenses` 查看，或阅读 [docs/THIRD_PARTY_LICENSES.txt](docs/THIRD_PARTY_LICENSES.txt)。
