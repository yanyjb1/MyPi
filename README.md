<h1 align="center">MyPi</h1>

<p align="center">
  轻量、低内存、多端共享的 Rust 编码代理（Coding Agent）——单二进制打包后台会话服务、原生终端界面（TUI）、HTTP/WebSocket 桥接层与 100% 原生零框架 WebUI。
</p>

<p align="center">
  <a href="README.en.md">English</a>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/rust-1.85%2B-orange" alt="Rust 1.85+" />
  <img src="https://img.shields.io/badge/license-Apache--2.0-blue" alt="License: Apache-2.0" />
  <img src="https://img.shields.io/badge/platform-Linux%20%7C%20Windows%20%7C%20macOS-lightgrey" alt="Platform: Linux | Windows | macOS" />
</p>

<p align="center">
  收发请求，组装上下文，工具循环。<br/>
  模型之外，再无开销。
</p>

![MyPi TUI 对话演示](https://raw.githubusercontent.com/yanyjb1/MyPi/assets/assets/random_demo.png)

<details>
<summary>更多界面截图（工具调用与启动主界面）</summary>

![MyPi 代码检索与工具卡片](https://raw.githubusercontent.com/yanyjb1/MyPi/assets/assets/grep_full.png)

![MyPi 启动主界面](https://raw.githubusercontent.com/yanyjb1/MyPi/assets/assets/empty_tui.png)

</details>

## 匠心独运

> 把 agent 还给 agent 的 agent。

### 极致轻量

全同步运行时告别tokio、syntect、ureq等一众库，单二进制不到 30 MiB（Linux ~14 MiB），单 TUI 常驻约 11 MB，空闲 CPU 0.00%，无论多长的会话，滚动、折叠/展开、恢复历史，快到无感，详见[性能实测](#性能实测)

RSS，CPU，硬盘空间，MyPi珍惜你的电脑，并以精细化的shell审批帮你管好你的Agent。（设置`config.server.agent.tools.auditYourself`为true即可。）

### 先天多前端圣体

所有前端共享同一个后台与 relay 缓冲池，同一个会话可以开多个前端，正在流式输出的那一轮照样无缝接上。

开放的桥接自带原生WebUI，并提供标准 HTTP/WebSocket 接口，telegram，微信，任何支持http协议的语言都能造出/接入你想要的前端。

### 先天DIY圣体

绝大多数定制无需重新编译。内置 `diy-mypi` Skill，直接在 MyPi 里说“帮我换个主题 / 改个 WebUI 配色 / 改一下自动重试间隔”，代理就会帮你改好，重启即刻生效；你也可以自己阅读[DIY.md](DIY.md)

系统提示词、压缩提示词、启用的工具集，皆可通过profiles自定义。

内置工具：read、grep、splice/edit、write、cd、alias、shell、kairos、mcp、task(subagent)/final、browser、search、fetch、todo、memo、skill、context、todo

不想要工具/语言/搜索服务商支持？MyPi采取注册制，取消注册，删除文件夹，重新编译，十分钟内，编译与bench皆能就位。（新增也同理。）

### 真分支回退与零拷贝历史

单一 SQLite 以保留你的对话历史，不做反复抄写，回退、压缩、分叉都只改映射引用，共享底层不可变数据块，通过 `config.server.pruneOnRewind` 自由选择保留分支还是彻底剪掉释放空间（另支持无损导入 DeepSeek 网页端多分支对话）。

### 面向代码设计的工具链

`read` / `grep` / `splice/edit` / `write` 协同（先读后改、行首锚点、批内事务），内置静态语法解析器、并调用外部二进制以兼顾性能和准确性，没有法官则不开庭，可通过`config.server.agent.tools.fs.langSupport`关闭。

### 可控拟人有头浏览器

接入本地浏览器（BiDi / CDP），复用真实登录态、遇到验证码可由真人接手，内置 32 套站点提纯规则（根据CSS Path筛选你想要的元素，可自定义以支持你的常用网站）把网页压成干净 Markdown。点击，滚动，截图，调研，让你的Agent为你代劳。

### 多智能体编排（实验性功能）

通过*.orchestrator.yml或*.orch.yml文件定义你的角色、并发数、重复次数、状态机、matrix、无痕探针

```sh
mypi conduct target.orchestrator.yml
mypi conduct target.orchestrator.yml --web # 启动网页观战台
mypi conduct target.orchestrator.yml --web --resume # 断点续跑
```

即刻开始多智能体推演！

如果你希望在学术研究中使用本项目的编排引擎（`mypi conduct`）进行多智能体推演，请参考[docs/REPLICATION.md](docs/REPLICATION.md)进行复现打包。

## 有所不为

1. 不在Windows平台做旧版PowerShell支持，只支持 [PowerShell 7+](https://github.com/powershell/powershell) 或 [niubash](https://github.com/unixwin/niubash)。（因此，请Windows平台的用户事先安装两者之一并加入`PATH`。）
2. 不做半吊子文件快照回滚，不内嵌 PDF 等重型文档解析器，也不接 LSP 或内嵌 IDE，harness只做harness该做的事。
3. 不内置login引导或OAuth登录，用户应该自己显式指定厂商、模型、上下文窗口等。

## 快速开始

### 1. 安装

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
- `image` （默认开启）：read工具看图自动压缩，减小图片体积。
- `acp`（默认关闭）：acp客户端和服务端支持。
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
          subagent: true
          multiply:
            - rate: 2
              window: "9:00-18:00"
          currency: CNY
          cost:
              input: 1
              output: 4
              cacheRead: 0.02
              cacheWrite: 0.0
```

- `protocol` 支持 `openai-completion`、`openai-deepseek`、`openai-response`、`anthropic-messages` 与 `google-gemini`。（更多常见的供应商配置，详见：[DIY.md](DIY.md#23-custom_headers-保留词与常见网关写法)）
- `apiKey` 支持明文或 `${ENV_VAR}` 环境变量展开；本地无鉴权网关可设置 `authHeader: false`。

通过`config.yaml`控制包括默认模型在内的更多项目，例如：

```yaml
config:
  ui:
    lang: zh
```

关于`config.yaml`的所有字段，详见：[DIY.md#1-configyaml-字段详解](DIY.md#1-configyaml-字段详解)

### 3. 启动

```sh
mypi # 打开原生终端界面（若后台服务未启动会自动拉起）

mypi --bridge # 启动本地 WebUI 与多端桥接服务（默认 http://127.0.0.1:8737，端口可自定义）
```

## 日常使用

### CLI参数

```sh
mypi                          # 在当前目录启动原生 TUI
mypi --resume                 # 打开会话恢复列表（按 Tab 切换当前目录 / 本机全部目录）
mypi attach <id>              # 直接附着到指定编号的历史会话
mypi --model <provider:id>    # 仅本次启动临时覆盖模型
mypi --bridge                 # 启动本地 WebUI 与外部机器人桥接服务（加 --lan 允许局域网访问）
mypi --server                 # 单独运行无头后台服务（最后一个前端断开后自动退出）
mypi --bench                  # 在隔离临时目录运行性能回归压测（可用 --rate N 调整负载）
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
- 外部适配器：`adapters/` 目录自带零重型依赖的 Python 实战样板（Telegram、微信、多代理监工 CLI），可由 `adapters.yml` 统一托管启停。
- 历史导入：`scripts/import_deepseek.py` 支持把 DeepSeek 网页端导出的多分支对话无损导入 MyPi 数据库。

完整配置项、三层覆盖机制与源码二开说明见 [DIY.md](DIY.md) 与 [MAP.md](MAP.md)。

## 性能实测

跨平台（Linux / Windows / macOS，含 x86_64 / arm64 / i686）性能数据由 GitHub Actions 自动构建的二进制运行 `mypi --bench` 实测汇总，见 [BENCHMARK.md](https://github.com/yanyjb1/MyPi/blob/bench/BENCHMARK.md)。

你可以随时运行 `mypi --bench` 测试本应用在目标机器上的性能，并以`--rate N`来提升至预期负载。

## 许可证

MyPi 基于 Apache License 2.0 开源，详见 [LICENSE](LICENSE)。第三方依赖许可声明可运行 `mypi --licenses` 查看，或阅读 [docs/THIRD_PARTY_LICENSES.txt](docs/THIRD_PARTY_LICENSES.txt)。
