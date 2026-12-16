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

## 为什么选择 MyPi

- 极低资源占用：不引入 tokio 等重型异步运行时，纯同步多线程加显式内存归还，单 TUI 常驻约 11 MB，空闲 CPU 0.00%。
- 一个后台，多端同步：终端 TUI、浏览器 WebUI、Telegram、微信和自动化监工脚本共享同一个后台服务与 SQLite 数据库，随时切换不丢上下文。
- 真分支回退与零拷贝历史：回退与压缩共享底层不可变数据块，开启分支保留后可在历史树中自由分叉、对比与穿梭，不重复存储。（且支持导入DeepSeek网页端对话）
- 面向代码设计的工具链：`read` / `grep` / `splice` / `write` 协同（先读后改、行首锚点、批内事务），内置命令守卫与进程树容器，子进程整树回收。
- 可控的有头浏览器：接管本地浏览器（BiDi / CDP），复用真实登录态、遇到验证码可由真人接手，内置 29 套站点提纯规则（可自定义）把网页压成干净 Markdown。
- 天生为 DIY 而生：绝大多数定制无需重新编译。内置 `diy-mypi` Skill，直接在 MyPi 里说“帮我加个模型 / 换个主题 / 改个 WebUI 配色”，代理就会按规范帮你改好。

## 性能实测

以下为实验用机 Linux x86_64 运行 `mypi --bench --quick` 的实测结果（5 个并发独立 TUI 进程、共 3850 次 HTTP 请求、100 万上下文窗口 / 80 万自动压缩、单回合最高 20 万 CJK 字符输出）：

| 指标 | 实测数据 |
| --- | --- |
| 冷启动（含拉起后台服务） | 30.93 ms |
| 热启动（复用已运行后台） | 10.07 ms |
| 服务端 RSS（5 并发会话，均值 / 峰值） | 34.7 / 56.9 MB |
| 单 TUI 进程 RSS（均值 / 峰值） | 11.2 / 28.8 MB |
| 恢复历史会话首帧延迟 | 7.72 ~ 20.38 ms |
| 历史区滚动帧耗时（p80 / p99） | 0.34 ~ 0.47 / 1.21 ~ 1.95 ms |
| 空闲状态 CPU（服务端 / TUI） | 0.00% / 0.00% |

你可以随时在本机运行 `mypi --bench --quick` 测试你自己的机器。

## 快速开始

### 1. 安装

推荐直接从 GitHub Releases 下载对应平台的预编译单文件二进制（Linux / Windows / macOS），放入 `PATH` 即可运行，无需安装任何运行时依赖。

Windows 平台前置要求：MyPi 在 Windows 上仅支持 PowerShell 7+（`pwsh.exe`，不支持系统自带的旧版 Windows PowerShell 5.1）或 niubash（`niu.exe`，Rust 生态的 Shell）。由于默认 Profile 启用了 `shell` 工具，如果未安装上述任一 Shell 并加入 `PATH`，默认配置下将无法启动。

如果你希望从源码构建，请参见下文「从源码构建」。

### 2. 配置模型

MyPi 采用显式配置，不会猜测隐藏密钥。首次运行会在配置目录生成模板文件，请编辑其中的 `models.yml` 填入你自己的接口与密钥：

- Linux：`~/.config/mypi/models.yml`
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

- `protocol` 支持 `openai-completion`（使用 `max_completion_tokens`）和 `openai-deepseek`（使用 `max_tokens`）。
- `apiKey` 支持明文或 `${ENV_VAR}` 环境变量展开；本地无鉴权网关可设置 `authHeader: false`。
- `contextWindow` 与 `maxOutputTokens` 为必填项，用于上下文进度、压缩触发与输出上限控制。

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

```bash
# 打开原生终端界面（若后台服务未启动会自动拉起）
mypi

# 启动本地 WebUI 与多端桥接服务（默认 http://127.0.0.1:8737）
mypi --bridge
```

## 日常使用

### 常用启动命令

| 命令 | 作用 |
| --- | --- |
| `mypi` | 在当前目录启动原生 TUI |
| `mypi --resume` | 打开会话恢复列表（按 `Tab` 切换当前目录 / 本机全部目录） |
| `mypi attach <id>` | 直接附着到指定编号的历史会话 |
| `mypi --model <provider:id>` | 仅本次启动临时覆盖模型 |
| `mypi --bridge` | 启动本地 WebUI 与外部机器人桥接服务（加 `--lan` 允许局域网访问） |
| `mypi --server` | 单独运行无头后台服务（最后一个前端断开后自动退出） |
| `mypi --bench --quick` | 在隔离临时目录运行快速性能回归压测 |

### TUI 常用斜杠命令与快捷键

常用斜杠命令：

- `/resume`：切换或恢复历史会话
- `/switch <provider:model>`：会话中热切换模型
- `/compact [保留字数] [重点]`：手动压缩上下文
- `/profile <name>`：切换角色配置（提示词、工具白名单等）
- `/effort <level>`：调整推理思考强度
- `/hub`：查看并切换子代理会话
- `/skills <name>`：启用内置或自定义 Skill
- `/memo`：查看或记录会话备忘
- `/new` / `/q`：新建会话 / 退出当前客户端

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

## 从源码构建

需要 Rust 1.85 及以上（edition 2024）：

```bash
# 默认构建（含浏览器工具族）
cargo build --release

# 精简构建（不含浏览器控制与 HTML 提纯工具）
cargo build --release --no-default-features

# 发布配置（全量 LTO + strip，产物体积最小）
cargo build --profile dist
```

可选 Feature：

- `browser`（默认开启）：有头浏览器调试客户端（BiDi / CDP）与网页提纯工具。
- `figures_in_tui`（默认关闭）：终端内看图页（`/figures`，支持 Kitty / Sixel / iTerm2 / 半块字符协议）。

## 许可证

MyPi 基于 Apache License 2.0 开源，详见 [LICENSE](LICENSE)。第三方依赖许可声明可运行 `mypi --licenses` 查看，或阅读 [docs/THIRD_PARTY_LICENSES.txt](docs/THIRD_PARTY_LICENSES.txt)。
