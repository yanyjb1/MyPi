# MyPi DIY 指南

MyPi 的设计目标之一就是“好拆好改”：绝大多数定制都不需要重新编译 Rust，只要编辑 `~/.config/mypi/` 下的纯文本配置、Markdown、JSON、CSS 或 JS 即可生效。日常改配置、换主题或调 WebUI 也可以直接在 MyPi 里运行 `/skills diy-mypi` 让代理代劳；本文按模块列出所有可以自由魔改的入口。

---

## 1. 三层配置覆盖与环境隔离

`config.yaml` 的解析按以下优先级从高到低逐键覆盖（某个键写错只会发出告警并回退到下一层，不会炸掉整个配置）：

1. 当前启动目录的 `<project>/.mypi/config.yaml`（只认当前目录，不向上级目录乱翻）
2. 全局目录 `~/.config/mypi/config.yaml`（Windows 为 `%APPDATA%\mypi\config.yaml`）
3. 内置默认值（定义在 `src/server/config/schema.rs`）

完全隔离一套独立实验环境（例如测试新模型或压测，不碰日常配置与历史库）：

```bash
MYPI_CONFIG_DIR=/tmp/mypi-exp XDG_DATA_HOME=/tmp/mypi-exp-data mypi
```

---

## 2. 定制 Profile：提示词、工具白名单与压缩风格

在 `~/.config/mypi/profiles/` 或项目 `<project>/.mypi/profiles/` 下新建文件夹即可注册一个 Profile（支持多层子目录，例如 `profiles/team/review/` 会注册为 `team.review`）。会话开场前在 TUI 里用 `/profile <name>` 切换。

一个 Profile 目录里可以按需放 3 个文件：

- `system.md`：覆盖系统提示词。
- `compact.md`：覆盖上下文压缩提示词（支持 `{{focus}}` 占位符）。
- `tools.yaml`：定制该角色允许使用的工具列表，例如打造一个纯写作或无 shell 的安全编程助手：

```yaml
enabled:
  - read
  - grep
  - splice
  - write
  - todo
  - memo
```


小技巧：通过 `mypi --bridge` 创建会话时，桥接层会自动把 `profile` 设为适配器名（如果前端没显式指定）。所以你可以给 `webui`、`telegram`、`weixin` 各自准备一份 `profiles/<adapter>/system.md`，让不同终端里的助手拥有完全不同的语气与工具集。

---

## 3. 魔改 `models.yml`：动态请求头、重试码与子代理路由

`models.yml` 除了填基础 `baseUrl` 和 `apiKey`，还支持几个非常适合折腾的扩展字段：

```yaml
providers:
  custom:
    baseUrl: https://your-gateway.example/v1
    protocol: openai-completion
    apiKey: ${MY_GATEWAY_KEY}
    authHeader: true
    retry_statuses: [400, 403, 502, 503]
    custom_headers:
      - X-Session-Id: "{{uuid4_session}}"
      - X-Compact-Epoch: "{{uuid_compact}}"
      - X-Req-Trace: "mypi-{{random8_request}}"
      - User-Agent: ""
    models:
      - id: my-reasoner
        name: My Reasoner
        contextWindow: 200000
        maxOutputTokens: 16384
        vision: true
        subagent: true
        reasoningEfforts: [low, medium, high]
        currency: USD
        cost:
          input: 3.0
          output: 15.0
          cacheRead: 0.3
          cacheWrite: 3.75
```

- `custom_headers`：按顺序生效；值为空字符串 `""` 会删掉同名的内置头或协议头（如 `User-Agent` / `Accept`）。支持 6 种保留词，既可以裸写（如 `uuid4_session`），也可以放进 `{{...}}` 插值：
  - `uuid_<scale>`：32 位小写十六进制（无横杠）
  - `uuid4_<scale>`：标准 36 位带横杠的小写 UUID v4
  - `random<N>_<scale>`：1 到 64 位十进制数字
  - `hex<N>_<scale>`：1 到 64 位小写十六进制
  - `timestamp_<scale>`：Unix 秒时间戳
  - `timestamp_ms_<scale>`：Unix 毫秒时间戳
- 4 档刷新周期 `<scale>`：
  - `session`：整个会话固定，切换模型时重置
  - `compact`：单次上下文窗口内固定，每次压缩后重置
  - `request`：一轮对话内固定，本轮重试间保持不变
  - `onetime`：每次 HTTP 请求尝试都重新生成
- `subagent: true`：标记该模型可被 `task` 工具分配给子代理使用。
- `reasoningEfforts`：声明后即可在 TUI 用 `/effort <rung>` 或 WebUI 胶囊实时切换思考强度。

### 3.1 常见网关的 `custom_headers` 写法

直接复制到对应 provider 下按需增删即可：

OpenRouter（应用归因，便于在后台按应用查看用量）：

```yaml
custom_headers:
  - HTTP-Referer: "https://github.com/your-org/your-app"
  - X-Title: "mypi"
```

OpenCode Go / Zen（会话缓存亲和）：

```yaml
custom_headers:
  - x-opencode-session: "{{uuid4_session}}"
  - User-Agent: "mypi"
```

Anthropic / Claude Code 兼容代理（会话归因 + 每次尝试独立请求 ID）：

```yaml
custom_headers:
  - X-Claude-Code-Session-Id: "{{uuid4_session}}"
  - x-client-request-id: "{{uuid4_onetime}}"
```

OpenAI / Codex 兼容代理（会话亲和 + 每次尝试独立请求 ID）：

```yaml
custom_headers:
  - session-id: "{{uuid4_session}}"
  - x-client-request-id: "{{uuid4_onetime}}"
```

通用聚合网关（Bifrost、LiteLLM、LLMGateway 等）：

```yaml
custom_headers:
  - x-session-id: "{{uuid4_session}}"
  - x-request-id: "{{uuid4_onetime}}"
```

链路追踪与时间戳（W3C `traceparent` + 防重放毫秒时间戳）：

```yaml
custom_headers:
  - traceparent: "00-{{uuid_request}}-{{hex16_onetime}}-01"
  - X-Request-Timestamp: "{{timestamp_ms_onetime}}"
```

覆盖或去掉默认请求头（默认会带 `User-Agent: mypi/<version>` 和 `Accept: application/json`）：

```yaml
custom_headers:
  - User-Agent: ""
  - Accept: ""
```

---

## 4. 零打包热改 WebUI

`mypi --bridge` 首次启动会把内嵌 WebUI 释放到 `~/.config/mypi/webui/`，之后每次浏览器请求都会优先读磁盘文件。你可以直接用编辑器修改并按 `F5` 看效果：

1. 改配色与排版：编辑 `~/.config/mypi/webui/styles/02-tokens.css`，直接调整深浅色 CSS 变量（`--accent`、字体、阅读列宽、语法高亮色）。
2. 改全局快捷键：编辑 `~/.config/mypi/webui/keymaps.json`（默认 `Ctrl+Alt+O` 折叠全部工具卡、`Ctrl+Alt+Y` 折叠全部思考块）。
3. 改聊天流与组件逻辑：所有文件均严格小于 800 行、无打包构建，直接改 `js/` 下的原生 ES module 即可。
4. 新增右侧抽屉 Panel 插件：参考 `src/ui/bridge/adapter/web/panels/`（如 `citation`、`hub`、`memo`、`usage`、`webpage`），通过 `PanelRegistry` 注册 `{ id, label, css, template(), load(session), fill(node, session) }`，由命令触发注入 `#panel`，无需改动 `.panel-head` 或 `panel.css`。

---

## 5. TUI 视觉与交互偏好定制

### 5.1 语法高亮主题

内置 8 套 JSON 调色板放在 `~/.config/mypi/themes/`：`titanium`、`tokyo-night`、`dracula`、`gruvbox`、`monokai`、`nord`、`cyberpunk`、`synthwave`。

在 `config.yaml` 里指定名字或任意绝对路径即可切换：

```yaml
config:
  ui:
    tui:
      theme:
        syntax: tokyo-night
```

自己写主题文件只需定义 8 个语义槽位（支持 `#rrggbb`、256 色编号、`vars` 变量引用或 `""` 复位终端默认色）：`comment`、`keyword`、`function`、`string`、`number`、`type`、`operator`、`punctuation`。

### 5.2 防误触、滚动与账单偏好

```yaml
config:
  server:
    pruneOnRewind: false
    agent:
      loop:
        autoPrepare: true
    platform:
      timezone: UTC+8
  ui:
    lang: zh
    tui:
      fx:
        currency: CNY
        usdCny: 6.0
      zone:
        tree:
          cherishYourWords: true
        main:
          history:
            focusLine: 3
            scrollHeight: 5
            cardFoldBudget: 10
            todoFold: 8
```

- `cherishYourWords: true`：把 `/tree` 里的 `Enter` 和 `Shift+Enter` 对调，避免手滑按回车直接触发回退。
- `pruneOnRewind: false`（默认即为 `false`）：把回退从原地裁剪切换为分叉出新分支，配合 `/tree` 和 WebUI 的 `< x / y >` 自由穿梭。

---

## 6. 100 行写出你自己的前端 Adapter

`mypi --bridge` 对外提供统一的 HTTP/SSE/WebSocket 协议（完整协议文档见 `src/ui/bridge/API.md`）。任何能发 HTTP POST 的语言都能极速接入，仓库内 `adapters/` 目录自带 3 个零重型依赖的实战样板：

- `adapters/telegram/`：纯 Python 标准库 Telegram 机器人，支持图片/文档下载到本地工作区、单用户配对与 `host/attach` 保活。
- `adapters/weixin/`：纯 Python 标准库微信机器人，支持扫码登录与加密媒体收发。
- `adapters/supervisor/`：纯 Python 标准库多代理监工 CLI（`list`/`ask`/`wait`/`read`/`interrupt`），可让一个 AI 代理直接驱动另一个 MyPi 会话。

在 `~/.config/mypi/adapters.yml` 中注册你的适配器后，`mypi --bridge` 还能自动托管它的启动与退出生命周期：

```yaml
port: 8737

adapters:
  webui:
    forbid: [post/delete]
  my-bot:
    local-only: true
    thinking: false
    tools: false
    chunk: 4000
    forbid: [post/delete, post/default_model]
    command: "python3 /path/to/my_bot/app.py"
```

---

## 7. 定制浏览器站点提纯规则与 Skill

### 7.1 浏览器站点规则（`web-rules.json` + `web-rulesets/`）

MyPi 内置了 32 套站点规则放在 `~/.config/mypi/web-rulesets/`。如果你常让代理读某个内部文档站或特定博客，只需加一条正则匹配规则，把正文区域挑出来、扔掉侧边栏与广告：

```json
{
  "match": "^docs\\.example\\.com/",
  "keep": [
    {
      "selector": "article.main-content",
      "drop": [".toc", ".edit-on-github"],
      "plaintify": false
    }
  ]
}
```

### 7.2 自定义 Skill 与子代理模板

- Skill：放在 `~/.config/mypi/skills/<name>/SKILL.md`（可附带 `references/` 和 `scripts/`），开启 `config.server.agent.skillAutoInjection: true` 后新会话首条消息会自动列出可用 Skill 索引，也可在 TUI 中按名启用。
- 子代理模板：放在 `~/.config/mypi/agents/` 下，用 YAML front matter 声明 `tools` 列表，正文里用 `{{var}}` 占位符，供主会话的 `task` 工具以极低输出 token 派发专项任务。

---

## 8. 源码级二次开发：FS 多语言拓展与架构守卫

如果你准备直接改 Rust 源码，只需记住三条项目纪律：

1. 遵守 `tests/architecture.rs` 的单向分层表，新增模块先在 `ALLOWED` 里声明合法依赖，跑 `cargo test` 即可自动验证。
2. 扩展新编程语言支持时，在 `src/server/agent/tools/fs/lang/guages/` 下按正交能力槽位（大纲、高亮、干跑解析、格式化、静态检查、定向单测、模块图谱）增量实现，不强求一次补全所有槽位。
3. 保持单文件简洁（不超过 800 行，尽量在 500 行以内），`mod.rs` 只做模块声明与导出，注释统一使用单行英文 `//`。

---

## 9. 核心设计巧思

下面按“为什么这样设计、解决什么痛点、预设了什么模型/上下文假设、由哪些配置控制”四个维度拆解 MyPi 的关键设计。

### 9.1 极简依赖与主动内存归还

- 为什么这样设计：传统 Rust 代理常引入重型异步运行时与大堆依赖，长驻后跨线程释放导致 glibc 堆内存只涨不跌。MyPi 全仓不引入 tokio，在服务端启动时把 glibc 堆 arena 上限锁在 2（`M_ARENA_MAX = 2`），并在释放大请求体、落盘工具结果、冲刷大 IPC 帧等低谷时刻显式调用 `malloc_trim(0)` 归还空闲页。
- TUI 侧配合：历史区采用单调编号槽位 + 惰性渲染产物层 + 预算淘汰（`cacheMargin`、`overscan`），内存复杂度绑定在屏幕可见窗口而不是对话总长度，即使上万轮长会话也不膨胀。
- 相关配置：
  - `config.ui.tui.zone.main.history.cacheMargin`（默认 `64`）
  - `config.ui.tui.zone.main.history.overscan`（默认 `12`）
  - `config.ui.tui.zone.main.history.cardFoldBudget`（默认 `10`）

### 9.2 FS 四件套与多语言结构化拓展

- 为什么这样设计：对绝大多数大模型而言，输出 token 既慢又贵，且模型极易在长文件里算错行号或重复吐出大段旧代码。MyPi 用协同的 FS 四件套（`read`、`grep`、`splice`、`write`）取代简陋的整文件覆写或纯文本 diff。
- 解决的痛点与模型假设：
  - 先读后改授权：修改已有文件前必须先通过 `read` 或 `grep` 获取内容校验和；失败的编辑不会吊销授权，只要文件本身没有变动即可直接重试。
  - 行首锚点与搬运宏：`splice` 用 `行号 + 行首词`（如 `12 pub`）防止行号漂移，支持 `@@COPY(a..b)@@`、`@@CUT(a..b)@@` 及跨文件搬运宏，让模型移动代码时零输出 token 重写。
  - 批内事务与延迟格式化：同一轮内多次编辑先做干跑语法门禁、不立刻格式化，避免行号中途漂移；消息结束或无 shell 模式下写入虚拟 `.commitmessage` 时统一跑格式化、静态检查和定向单测。
  - 18 语言零依赖拓展：通过正交能力槽位调用本机已有工具链（`rustfmt`/`cargo`/`ruff` 等），不给二进制增加任何解析器依赖，缺工具时静默降级。
  - 溢出即归档：超长工具输出自动落入 `artifacts` 表并给模型一个 4 位短引用 `#abcd`，模型在 shell 里写 `#abcd` 时自动透明还原为临时文件路径。
- 相关配置：
  - `config.server.agent.tools.fs.langSupport`（默认 `true`）
  - `config.server.agent.tools.grep.deepMax` / `foldMax`（默认 `6` / `25`）
  - `config.server.agent.tools.outputMaxLines` / `outputMaxBytes`（默认 `120` / `32768`）

### 9.3 不做传统沙箱，改用命令守卫与进程树容器

- 为什么这样设计：重型容器或 OS 沙箱经常破坏真实开发环境（编译器缓存、本地数据库、系统工具链全废），让人不得不关掉沙箱。MyPi 选择不做虚拟隔离，而是用三层务实机制兜底：
  1. 原子命令守卫：在展开别名与 `#ref` 之后按 Shell 方言拆解原子命令，分为两档——高危毁机命令直接拦截（`Block`），跨工作区删除或破坏性 git 操作给出告警（`Warn`）。
  2. 可选人工审计：`auditYourself` 开启后，所有 `Warn` 级命令暂停等待用户逐条放行或加入白名单。
  3. 进程树容器：所有子命令统一经由常驻 `process-fork` 线程创建在独立会话组 / Windows Job Object 中，打断或退出时整棵子进程树干净回收，不留僵尸后台进程。
- 相关配置：
  - `config.server.agent.tools.auditYourself`（默认 `false`）
  - `config.server.agent.tools.shell` / `shellTimeout`（默认自动探测 / `600` 秒）
  - `config.server.agent.tools.aliases`

### 9.4 区间索引、零拷贝共享块与分支回退

- 为什么这样设计：传统线性历史在回退、分叉或上下文压缩时要么直接删数据，要么整份深拷贝对话导致数据库膨胀。MyPi 让 `turns.blocks` 仅记录闭区间列表（如 `[[1, 4], [9, 12]]`），底层 `blocks` 不可变且零拷贝共享。
- 解决的痛点：
  - `pruneOnRewind = false` 分叉回退时，新分支只新建极轻量的 `turns` 索引行抄下前缀区间，底层大块文本零复制；垃圾回收（`sweep`）按所有存活轮次的并集保留共享块，只有当整棵树彻底删除时才回收。
  - Compaction 压缩时，保留尾巴（`retainTail`）通过 `borrowed` 轮次借回旧块，且只把被替换区间送给模型总结，尽量保住前缀 Prompt Cache 命中率；若总结反而比原文更长则自动放弃，绝不越压越长。
  - 协议保持扁平：`call/init` 继续返回当前分支的线性结构，同时附带同根全部分支的扁平数组，TUI 的 `/tree` 视图和 WebUI 的 `< x / y >` 切换器各自在前端按需组装，不污染线性渲染主路径。
- 相关配置：
  - `config.server.pruneOnRewind`（默认 `false`，开启分支回退；设为 `true` 则原地裁剪）
  - `config.server.request.compact.retainTail` / `instructionFile`

### 9.5 100% 原生零框架 WebUI 与单端口多端桥接

- 为什么这样设计：前端打包链（Node.js / npm / Vite / React）往往比后端本体还重，且用户想改个配色或加个小面板还得配全套前端环境。MyPi 的 WebUI 100% 原生 HTML/CSS/JS，编译进二进制并在首次运行释放到 `~/.config/mypi/webui/`，改完刷新浏览器立刻生效。
- 交互与架构亮点：
  - 右侧半圆径向表盘（Dial）用于快速滚轮跳轮；聊天流内联 `< x / y >` 切换分支；`PanelRegistry` 驱动右侧抽屉按需挂载用量、备忘、引用来源与子代理面板。
  - 桥接层（`mypi --bridge`）在单个端口同时服务静态 WebUI、HTTP/SSE 与 WebSocket，按 `adapters.yml` 为每个外部前端定制能力裁剪（是否下发思考、工具调用、按字数分片、禁用危险操作）并提供 `host/attach` 保活，让 Telegram、微信和自动化监工脚本在无人盯屏时也能保住会话运行态与 Prompt Cache。
- 相关配置：`~/.config/mypi/adapters.yml`、`~/.config/mypi/webui/keymaps.json`、`~/.config/mypi/webui/styles/02-tokens.css`。

### 9.6 有头浏览器与 32 套站点提纯规则集

- 为什么这样设计：无头浏览器极易触发反爬校验且丢登录态，而原始网页 HTML 塞满导航栏与广告，直接喂给模型会白白烧掉大量上下文。MyPi 的浏览器工具默认有头运行、复用持久配置目录，遇到人机验证直接抬起窗口交由真人处理；同时内置 32 套覆盖中外新闻、知网、北大法宝、公众号等站点的正则提纯规则，把正文干净压成 Markdown 再交给模型。
- 相关配置：
  - `config.server.agent.tools.browser.{bin, profileDir, idleSecs, extraArgs}`
  - `~/.config/mypi/web-rules.json` 与 `web-rulesets/*.json`
