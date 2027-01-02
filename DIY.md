# MyPi DIY 指南

MyPi 的设计目标之一是“好拆好改”：绝大多数定制都不需要重新编译 Rust，直接编辑配置目录下的纯文本文件即可生效。日常改配置、配模型、写 Profile 或调 WebUI 也可以直接在 MyPi 里运行 `/skills diy-mypi` 让代理代劳。

配置目录位置：
- 若设置了 `MYPI_CONFIG_DIR`，所有配置文件均读写该目录（不再叠读项目级 `.mypi/`）。
- Linux / macOS：`~/.config/mypi/`（历史库默认在 `~/.local/share/mypi/history.db`）。
- Windows：`%APPDATA%\mypi\`（历史库默认在 `%LOCALAPPDATA%\mypi\history.db`）。

完全隔离一套实验环境（不碰日常配置与历史库）：

```sh
MYPI_CONFIG_DIR=/tmp/mypi-exp XDG_DATA_HOME=/tmp/mypi-exp-data mypi
```

---

## 1. `config.yaml` 字段详解

`config.yaml` 按三层优先级逐键覆盖（某个键写错类型只会发出告警并回退到下一层，不会炸掉启动）：
1. 当前启动目录的 `<cwd>/.mypi/config.yaml`（只认当前目录，不向上级目录搜索）
2. 全局配置目录的 `config.yaml`
3. 内置默认值（定义在 `src/server/config/schema.rs`）

所有键都挂在顶层 `config:` 下。下面按影响领域分类，逐项写明合法类型、默认值以及它具体影响内存还是应用行为。

### 1.1 模型、请求与重试（影响网络行为与响应流式体验）

- `server.api.defaultModel`（字符串或 null，默认 `null`）：新会话默认使用的 `provider:model_id`；TUI 的 `/model` 会写回这里。
- `server.request.streaming`（枚举 `immediate` | `buffered`，默认 `immediate`）：控制前端流式推送方式；`immediate` 逐 chunk 推送，`buffered` 等整个内容块收完再一次推送。
- `server.request.maxRetries`（整数，默认 `10`）：单次模型请求失败后的最大重试次数（不含首次）。
- `server.request.retryInterval`（整数秒，默认 `30`）：两次重试之间的等待间隔。
- `server.request.retryTimeout`（整数秒，默认 `120`）：单次请求等待响应头的超时时间。

### 1.2 压缩与分支历史（影响上下文行为与历史存储方式）

- `server.pruneOnRewind`（布尔，默认 `false`）：控制回退行为；`false` 时回退会分叉出新分支、零拷贝保留旧分支历史，`true` 时原地裁剪掉回退点之后的记录。
- `server.request.compact.retainTail`（整数字符数，默认 `0`）：压缩时原样保留的尾部字符数；`0` 表示整段历史全部送去总结。
- `server.request.compact.instructionFile`（字符串路径或 null，默认 `null`）：全局自定义压缩提示词文件；若当前 Profile 目录自带 `compact.md`，则 Profile 优先。

### 1.3 代理循环与子代理（影响执行上限、内存占用与自动化行为）

- `server.agent.loop.maxToolCalls`（整数或 `false`，默认 `20000`）：单轮代理循环允许的工具调用总轮数上限，设为 `false` 关闭上限。
- `server.agent.loop.scrooge`（布尔，默认 `false`）：设为 `true` 时禁止会话中途热切换模型，防止破坏前缀缓存或计费口径。
- `server.agent.loop.autoPrepare`（布尔，默认 `false`）：设为 `true` 时，在新会话首条消息和每次压缩后的首条消息前自动注入工作区概览。
- `server.agent.skillAutoInjection`（布尔，默认 `true`）：新会话首条消息自动注入可用 Skill 名称与简介索引。
- `server.agent.subagent.maxToolCalls`（整数，默认 `1000`）：单个子代理（`task`）允许调用非 `final` 工具的上限。
- `server.agent.subagent.timeoutSecs`（整数秒，默认 `3600`）：单个子代理最长运行时长，超时自动终止。
- `server.agent.subagent.templateAutoInjection`（布尔，默认 `true`）：新会话系统提示词自动注入全局可用的子代理模板名列表。

### 1.4 工具链、Shell 与安全审批（影响工具行为、输出截断与后台内存）

- `server.agent.tools.shell`（字符串或 null，默认首次启动自动探测并写回）：命令执行后端。Unix 支持 `bash`、`zsh`、`sh`、`busybox`（探测顺序 `$SHELL` -> `bash` -> `zsh` -> `sh` -> `busybox`）；Windows 支持 `pwsh`、`niu`。
- `server.agent.tools.shellTimeout`（整数秒，默认 `600`）：单条 shell 命令的最长运行时间。
- `server.agent.tools.auditYourself`（布尔，默认 `false`）：安全审批开关；`false` 时 `Warn` 级命令直接执行并附带警告，`true` 时暂停等待用户确认放行或加白名单（高危 `Block` 级始终拦截）。
- `server.agent.tools.outputMaxLines`（整数，默认 `120`）：单次工具输出直接内联进上下文的最大行数，超出部分落入数据库归档并以 `@abcd` 短引用返回。
- `server.agent.tools.outputMaxBytes`（整数，默认 `32768`）：单次工具输出直接内联的最大字节数，超出即归档，直接影响上下文膨胀速度。
- `server.agent.tools.aliases`（字符串列表，默认 `[]`）：全局固定 shell 别名，格式为 `name=command`，对所有会话生效。
- `server.agent.tools.memoFolder`（字符串，默认 `""`）：`memo` 工具导出的落地目录，留空则使用系统默认下载目录。
- `server.agent.tools.grep.deepMax`（整数，默认 `6`）：`grep` 结果条目不超过此数时全文展开显示。
- `server.agent.tools.grep.foldMax`（整数，默认 `25`）：`grep` 结果在 `deepMax` 与 `foldMax` 之间时做摘要展开，超过 `foldMax` 则折叠为按文件计数。
- `server.agent.tools.fs.langSupport`（布尔，默认 `true`）：文件写入/编辑时是否调用语言解析器与外部工具链（语法门禁、静态检查、定向单测、提交格式化）；设为 `false` 跳过全部语言检查以换取极致速度。
- `server.agent.tools.browser.bin`（字符串或 null，默认 `null`）：本地浏览器可执行文件路径，使用 `browser` 工具前必须配置。
- `server.agent.tools.browser.profileDir`（字符串或 null，默认 `null`）：浏览器持久用户数据目录（保留登录态），留空则放在数据目录下。
- `server.agent.tools.browser.idleSecs`（整数秒，默认 `600`）：浏览器无操作超时自动关闭时间（影响常驻内存）。
- `server.agent.tools.browser.extraArgs`（字符串列表，默认 `[]`）：追加给浏览器启动命令的额外参数。
- `server.agent.tools.kairos.maxConcurrent`（整数，默认 `4`）：单会话允许同时运行的 `kairos` 后台任务数上限（影响并发与内存）。
- `server.agent.tools.kairos.timeoutSecs`（整数秒，默认 `3600`）：后台任务默认超时时间。
- `server.agent.tools.kairos.maxOutputBytes`（整数，默认 `8388608`）：单个后台任务最多保留的输出字节数（8 MiB，直接影响后台内存峰值）。
- `server.agent.tools.kairos.maxRetained`（整数，默认 `8`）：单会话最多保留多少条已完成但未读的后台任务结果（直接影响内存）。

### 1.5 平台与跨进程（影响时区、路径与通信方式）

- `server.platform.timezone`（字符串或 null，默认 `null`）：固定 UTC 偏移量（如 `UTC+8`），用于账单分时倍率与时间展示；留空则用本机时区。
- `server.platform.home`（字符串或 null，默认 `null`）：覆盖全局 `~` 展开指向的目录；留空则用系统主目录。
- `server.platform.ipc`（枚举 `os` | `unix` | `pipe`，默认 `os`）：客户端与服务端之间的本地 IPC 传输方式。

### 1.6 TUI 内存缓存、排版、主题与账单显示

影响 TUI 内存占用的字段：
- `ui.tui.zone.main.history.cacheMargin`（整数，默认 `64`）：历史区产物层常驻保留的消息块数量上限，越大回滚越快但 TUI 内存越高。
- `ui.tui.zone.main.history.overscan`（整数，默认 `12`）：视口边缘之外在滚动方向预渲染保留的消息块数，兼顾滚动流畅度与内存。

影响 TUI 视觉与交互行为的字段：
- `ui.lang`（枚举 `en` | `zh`，默认 `en`）：TUI 界面语言。
- `ui.tui.theme.syntax`（字符串，默认 `titanium`）：代码高亮主题名（内置 8 套：`titanium`、`tokyo-night`、`dracula`、`gruvbox`、`monokai`、`nord`、`cyberpunk`、`synthwave`）或自定义 JSON 主题文件的绝对路径。
- `ui.tui.zone.main.history.focusLine`（整数，默认 `3`）：块级跳转时焦点对齐到历史区顶部第几行。
- `ui.tui.zone.main.history.cardFoldBudget`（整数，默认 `10`）：工具卡片展开前允许显示的行数预算，超出自动折叠（保留首行、占位行与末尾 8 行）。
- `ui.tui.zone.main.history.scrollHeight`（整数，默认 `5`）：鼠标滚轮每格滚动的屏幕行数。
- `ui.tui.zone.main.history.todoFold`（布尔或整数，默认 `false`）：是否折叠任务清单；`true` 折叠为 8 行，填正整数 `N` 折叠为 `N` 行。
- `ui.tui.zone.tree.cherishYourWords`（布尔，默认 `false`）：设为 `true` 时把 `/tree` 里的 `Enter` （默认语义分叉/回退）和 `Shift+Enter` （默认语义聚焦）对调，防手滑回车直接回退。
- `ui.tui.zone.main.input.deco.gitScanInterval`（整数秒，默认 `3`）：状态栏定时扫描 git 分支与脏状态的间隔（设大可减少大仓库磁盘 IO）。
- `ui.tui.zone.main.reserved.usageAlign`（枚举 `left` | `center` | `right`，默认 `center`）：用量面板的水平对齐方式。
- `ui.tui.fx.currency`（枚举 `CNY` | `USD`，默认 `CNY`）：状态栏账单胶囊的显示币种。
- `ui.tui.fx.usdCny`（浮点数，默认 `6.0`）：美元兑人民币换算汇率，仅用于界面显示。

---

## 2. `models.yml` 预期字段与自定义头

`models.yml` 只读取全局配置目录（不走项目 `.mypi/`），用于存放供应商、鉴权、模型参数与本地计费表。缺失必填字段或 YAML 语法错误会导致拒绝启动。

### 2.1 Provider 级字段

顶层唯一合法键为 `providers`，其下每个 key 为供应商名（即 `provider:model_id` 的左半部分）：

- `baseUrl`（必填，字符串）：接口基地址，必须以 `http://` 或 `https://` 开头。
- `protocol`（必填，枚举）：协议类型，仅支持 `openai-completion`、`openai-deepseek`、`openai-response`、`anthropic-messages`、`google-gemini`。
- `apiKey`（必填，字符串）：明文密钥或 `${ENV_VAR}` 环境变量展开；无鉴权本地网关可填空串 `""`。所有通过 `${ENV_VAR}` 引用的环境变量会自动从 `shell` 和 `kairos` 工具子进程中剔除，防止代理读取。
- `models`（必填，非空列表）：该供应商下的模型条目列表。
- `authHeader`（可选，布尔，默认 `true`）：设为 `false` 时完全不发送 `Authorization` 头。
- `retry_statuses`（可选，整数列表）：除内置 `429` 外额外触发重试的 HTTP 状态码（如 `[400, 403, 502, 503]`）。
- `custom_headers`（可选，单键值对映射列表）：按声明顺序追加、覆盖或删除 HTTP 请求头。

### 2.2 Model 级字段

- `id`（必填，字符串）：发往接口的真实模型 ID。
- `contextWindow`（必填，正整数）：上下文窗口大小（token）。
- `maxOutputTokens`（必填，正整数）：单次最大输出 token 数。
- `name`（可选，字符串）：界面展示名，缺省回退为 `id`。
- `vision`（可选，布尔，默认 `false`）：模型是否支持图片输入。
- `subagent`（可选，布尔，默认 `false`）：是否允许 `task` 工具把该模型分配给子代理。
- `reasoningEfforts`（可选，字符串列表）：支持的推理强度挡位，合法值：`none`、`minimal`、`low`、`medium`、`high`、`xhigh`、`max`（配置后可用 `/effort` 切换）。
- `currency`（可选，枚举 `CNY` | `USD`，默认 `CNY`）：下面 `cost` 单价所用的币种。
- `cost`（可选，映射）：每百万 token 单价，支持 4 个非负浮点数键：`input`、`output`、`cacheRead`、`cacheWrite`。
- `multiply`（可选，规则列表）：阶梯/分时计费倍率，每条规则含 `rate`（正浮点数）以及至少一个触发条件：`window`（时段如 `"9:00-18:00"`，按配置时区判定）或 `context_above`（上下文超过该 token 数时生效）；同维度取最高倍率，跨维度相乘。
- `auto_compact`（可选，正整数）：上下文 token 达到该阈值时自动触发压缩，缺省不启用。
- `sampling`（可选，映射）：采样参数覆盖，支持 `temperature`（浮点数）、`top_p`（浮点数）、`seed`（整数）。

完整示例：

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
        auto_compact: 140000
        sampling:
          temperature: 0.2
          seed: 42
        currency: CNY
        cost:
          input: 2.0
          output: 8.0
          cacheRead: 0.2
          cacheWrite: 2.5
        multiply:
          - rate: 2
            window: "9:00-18:00"
          - rate: 1.5
            context_above: 128000
```

### 2.3 `custom_headers` 保留词与常见网关写法

每条请求默认携带 `User-Agent: mypi/<version>` 和 `Accept: application/json`。在 `custom_headers` 中写入同名头会覆盖它，写入空串 `""` 会直接删掉该头。

支持 6 种动态保留词（可裸写，也可放进 `"prefix-{{...}}"` 插值）：
- `uuid_<scale>`：32 位小写十六进制（无横杠）
- `uuid4_<scale>`：标准 36 位带横杠小写 UUID v4
- `random<N>_<scale>`：1 到 64 位十进制数字
- `hex<N>_<scale>`：1 到 64 位小写十六进制
- `timestamp_<scale>`：Unix 秒时间戳
- `timestamp_ms_<scale>`：Unix 毫秒时间戳

4 档刷新周期 `<scale>`：
- `session`：整个会话固定，切换模型时重置
- `compact`：单次上下文窗口内固定，每次压缩后重置
- `request`：单轮对话内固定，本轮重试期间不变
- `onetime`：每次 HTTP 请求尝试都重新生成

常见网关写法（直接复制到对应 provider 下）：

OpenRouter（应用归因）：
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

Anthropic / Claude Code 兼容代理：
```yaml
custom_headers:
  - X-Claude-Code-Session-Id: "{{uuid4_session}}"
  - x-client-request-id: "{{uuid4_onetime}}"
```

OpenAI / Codex 兼容代理：
```yaml
custom_headers:
  - session-id: "{{uuid4_session}}"
  - x-client-request-id: "{{uuid4_onetime}}"
```

通用聚合网关（Bifrost / LiteLLM / LLMGateway）：
```yaml
custom_headers:
  - x-session-id: "{{uuid4_session}}"
  - x-request-id: "{{uuid4_onetime}}"
```

W3C 链路追踪与防重放时间戳：
```yaml
custom_headers:
  - traceparent: "00-{{uuid_request}}-{{hex16_onetime}}-01"
  - X-Request-Timestamp: "{{timestamp_ms_onetime}}"
```

清空默认内置头：
```yaml
custom_headers:
  - User-Agent: ""
  - Accept: ""
```

---

## 3. Profile 层级、目录结构与自定义工具集

### 3.1 发现层级与覆盖规则

Profile 按以下优先级从高到低解析（高优先级同名 Profile 会覆盖低优先级，并给出 shadowed 提示）：
1. 项目级：`<cwd>/.mypi/profiles/`（当未设置 `MYPI_CONFIG_DIR` 且当前目录存在 `.mypi/` 时）
2. 全局级：`~/.config/mypi/profiles/`（Windows 为 `%APPDATA%\mypi\profiles\`）
3. 编译内置：`default`、`chat`、`webui`

命名与冲突规则：
- 只要某个目录下存在 `system.md`，该目录就会被注册为一个 Profile。
- 多层子目录用 `.` 拼接注册名，例如 `profiles/team/review/system.md` 注册为 `team.review`，可在 TUI 开场前用 `/profile team.review` 切换。
- 如果同一个根目录下出现重名冲突，该名称会被标记为不可用并拒绝加载。
- 通过 `mypi --bridge` 创建会话时，若前端未显式传 `profile`，桥接层会默认用适配器名去匹配 Profile（例如 `webui`、`telegram`、`weixin`）；若该 Profile 不存在，自动回退为 `default`。

### 3.2 Profile 目录内的 3 个文件

- `system.md`（必填）：覆盖系统提示词。
- `compact.md`（可选）：覆盖上下文压缩提示词（支持 `{{focus}}` 占位符）；优先级高于 `config.server.request.compact.instructionFile`，缺失时依次回退到 `instructionFile` 和内置 `default/compact.md`。
- `tools.yaml`（可选）：声明该角色允许启用的工具白名单；缺失或格式非法时回退为开放全部工具。

`tools.yaml` 示例（无 shell 的纯只读/编辑安全助手）：

```yaml
enabled:
  - read
  - grep
  - splice
  - write
  - todo
  - memo
```

注意：`edit` 和 `splice` 是同一类文件修改的两种定位风格，如果 `enabled` 里同时写了两者，系统会自动丢弃 `edit` 并保留 `splice`。

全部可用内置工具名（共 19 个）：
`read`、`grep`、`splice`、`edit`、`write`、`cd`、`alias`、`shell`、`kairos`、`mcp`、`task`、`final`、`browser`、`search`、`fetch`、`todo`、`memo`、`skill`、`context`。

补充：内置子代理模板位于 `~/.config/mypi/agents/`（内置 4 个：`explore`、`review`、`verify`、`worker`），用 YAML front matter 声明 `tools` 列表，正文支持 `{{var}}` 占位符，供主会话通过 `task` 工具调用。

---

## 4. `mypi conduct`（Orchestra 编排器）使用与配套配置

Orchestra 是 MyPi 的多智能体实验与推演前端，通过外部 `judge` 脚本驱动多角色交互、参数矩阵展开与无痕探针采集。

启动命令：

```sh
mypi conduct target.orchestrator.yml
mypi conduct target.orchestrator.yml --web            # 启动网页观战台
mypi conduct target.orchestrator.yml --web --resume   # 从断点目录续跑
```

### 4.1 编排文件基本语法（`*.orchestrator.yml` 或 `*.orch.yml`）

顶层字段（`judge` 和 `roles` 必填）：

```yaml
judge: "python3 judge/judge.py"   # 必填，外部常驻脚本，在实验文件所在目录启动
max_rounds: 60                    # 可选，回合上限，默认 60
concurrency: 16                   # 可选，全分支共享最大并发会话数，默认 16
retries: 3                        # 可选，单次推理失败最大重试次数，默认 3
repeat: 1                         # 可选，每组 matrix 参数重复次数，默认 1
matrix:                           # 可选，参数矩阵笛卡尔积
  model: ["provider:a", "provider:b"]
```

角色声明（`roles`）：支持具体角色、CSV 批量展开（`from`）和数量复制（`count`）：

```yaml
roles:
  host_a:
    profile: debate-pro           # 必填（human: true 除外）
    label: 正方一辩               # 必填，观战台与日志展示名
    model: "{{model}}"            # 可选，可引用 matrix 参数；human: true 时禁止填写
    vars:                         # 可选，仅填充 profile system.md 里的 {{key}}
      stance: 支持
  human_player:
    human: true                   # 真人接管，仅支持单分支且必须配合 --web
    label: 真人玩家
  newbies:
    profile: probation-emp
    model: "{{model}}"
    from: data/newbies.csv        # 首行表头，label/model 为保留列，其余列转 vars
  audience:
    profile: passerby
    count: 8                      # 展开为 audience_0..7，自动注入 name/index
```

探针声明（`probe`，可选）：按回合无痕分叉提问，不污染角色主记忆：

```yaml
probe:
  - at: [0, 3]                    # 触发回合号列表，非空
    when: before                  # before | after，必填
    who: [host_a, newbies]        # 角色名或模板品类名（自动展开全部成员）
    times: 1                      # 可选，默认 1
    ask:
      - 你现在的真实想法是什么？
```

`judge` 通信协议（stdin/stdout 每行一个 JSON，调试日志写 stderr）：
- 引擎发给 judge 的事件：`start`（含 `round`、`roles`、`params`）、`load`（续跑恢复的 `state`）、`result`（调用返回的文件路径与字节偏移）、`end`。
- judge 可调用的 7 个内置函数：
  - `say`：`{"to": "all" | "角色名", "text": "..."}`，投入收件箱，不触发推理。
  - `wake`：`{"角色名": "文本", ...}`，并行唤醒推理，返回 `events.jsonl` 路径与各回复的 `{offset, len}`。
  - `probe`：动态触发探针，返回 `probes.jsonl` 路径与各回答的 `{offset, len}`。
  - `log`：`{"data": ...}`，向 `events.jsonl` 写入自定义记录。
  - `next_round`：跑完本轮 `after` 探针、回合号加一、跑下轮 `before` 探针。
  - `retry`：`{"role": "角色名"}`，无损回退该角色最近一次唤醒并重跑（旧回复留在分叉里）。
  - `stop`：跑完本轮 `after` 探针并结束分支。

输出默认落在 `runs/<实验名>/`：`index.jsonl`、`<分支id>/events.jsonl`、`<分支id>/probes.jsonl`、`<分支id>/checkpoint.json`。

### 4.2 建议的配套配置字段

跑批量推演或矩阵实验时，建议在项目 `.mypi/config.yaml` 和全局 `models.yml` 中配合以下字段：

- `config.server.agent.skillAutoInjection: false`：关闭首条消息自动注入 Skill 索引，避免污染社科/角色扮演实验上下文。
- `config.server.agent.subagent.templateAutoInjection: false`：关闭系统提示词自动注入子代理模板名列表。
- `config.server.agent.loop.autoPrepare: false`：保持关闭工作区概览自动注入，防止把本地目录信息塞进实验对话。
- `config.server.pruneOnRewind: false`：保持默认分支回退，确保 judge 的 `retry` 能无损保留旧回复分叉。
- `config.server.agent.tools.auditYourself: false`：关闭人工命令行审批，避免无人值守跑实验时卡死。
- `config.server.request.maxRetries` / `retryInterval` / `retryTimeout`：高并发矩阵下适当调大重试次数和超时，抗住网关限流。
- `models.yml` 里的 `retry_statuses`（如 `[400, 403, 502, 503]`）与 `sampling`（`temperature`、`seed`）：保证异常恢复和实验可复现性。

---

## 5. WebUI 热改（甜点区与限制）

`mypi --bridge` 首次启动会把内嵌的原生 WebUI 释放到 `~/.config/mypi/webui/`。此后浏览器请求文件时，桥接服务会优先读取磁盘上的文件，改完按 `F5` 刷新即刻生效，零打包步骤；删掉某个磁盘文件后，下次请求会自动回退到内置版本。

### 5.1 甜点区（推荐直接热改）

- 改配色、字体、阅读列宽与语法高亮色：编辑 `~/.config/mypi/webui/styles/02-tokens.css` 中的深浅色 CSS 变量（如 `--accent`）。
- 改全局快捷键：编辑 `~/.config/mypi/webui/keymaps.json`（默认 `Ctrl+Alt+O` 折叠全部工具卡、`Ctrl+Alt+Y` 折叠全部思考块）。
- 调整现有页面布局或交互逻辑：直接修改 `~/.config/mypi/webui/` 下已有的 `.html`、`styles/*.css` 或 `js/*.js` 原生 ES module。

### 5.2 明确限制（不能热改的部分）

1. 不能凭空新增未内嵌的文件：静态文件服务（`src/ui/bridge/adapter/web.rs`）会先核对请求路径是否存在于编译期 `include_dir!` 清单中，不在清单里的新文件会直接返回 `404`。
2. 后缀白名单限制：桥接只服务 `.html`、`.css`、`.js`、`.json` 四种文件，不提供本地图片、自定义字体等其他静态资源。
3. 需要新增文件或新增右侧抽屉 Panel 时，必须改源码 `src/ui/bridge/adapter/web/` 并重新编译：
   - 保持 100% 原生 HTML/CSS/JS，无前端框架和打包器，单文件不超过 800 行。
   - 新增面板通过 `PanelRegistry` 注册 `{ id, label, css, template(), load(session), fill(node, session) }`，由命令注入 `#panel`，不要往 `.panel-head` 或 `panel.css` 加切换按钮。

---

## 6. HTTP 桥协议与 `adapters.yml`

`mypi --bridge` 在单端口（默认 `127.0.0.1:8737`，加 `--lan` 监听局域网）同时提供静态 WebUI、HTTP RPC、SSE 事件流与 WebSocket。仓库 `adapters/` 目录自带零重型依赖的 Python 实战样板（`telegram`、`weixin`、`supervisor`）。

### 6.1 传输层与鉴权规则

- `GET /<path>`：读取 WebUI 静态文件（根路径 `/` 对应 `index.html`）。
- `POST /`（单请求体上限 8 MiB）：发送一个 JSON 帧，必须携带请求头 `X-Bridge-Adapter: <adapter名>`（该名字必须在 `adapters.yml` 中声明，否则拒收）。
- `subscribe/watch` 的 POST 请求会直接把该连接切换为 SSE 流式推送（`text/event-stream`）。
- WebSocket 连接同样支持双向帧收发，适合需要长连接实时流的客户端（如 WebUI）。

### 6.2 帧格式与 5 类合法指令

所有消息都是同一个 JSON 对象结构：

```json
{
  "kind": "call",
  "name": "sessions",
  "payload": {}
}
```

`payload` 始终为 JSON 对象（可为空 `{}`）。5 种 `kind` 及全部合法 `name`：

1. `call`（只读查询，不改状态）：
   - `init`、`blocks`、`meta`、`usage`、`todo`、`memo`、`children`、`config`、`pools`、`sessions`
2. `post`（写入操作）：
   - `init`（建会话，缺省 `profile` 时自动填入当前 adapter 名）、`meta`（通过 `name` 字段分发 `name`/`cwd`/`switch`/`effort`/`rewind`）、`delete`、`memo`、`default_model`、`interrupt`、`audit`、`mailbox`
3. `subscribe`（开轮次或订阅流）：
   - `watch`、`submit`、`compact`
4. `host`（桥接层会话保活，无人盯屏时保住运行态与缓存）：
   - `attach`（传 `session`）、`release`（传 `session`）、`list`
5. `local`（桥接层本机辅助查询）：
   - `list`（列目录）、`git`（查分支与脏状态）、`title`（查引用网页标题）

拒绝或错误响应统一返回带 `error` 字段的 JSON 对象（服务端拒绝形如 `{"error": {"kind", "key", "args"}}`，桥接层错误形如 `{"error": {"code", "message"}}`）。各指令的精确出入参字段以源码 `src/server/api/{call,post,subscribe}/<name>.rs` 为准。

### 6.3 `adapters.yml` 合法字段与预期输入

位于全局配置目录 `~/.config/mypi/adapters.yml`。解析启用了严格字段检查（`deny_unknown_fields`），写错字段名或 `adapters` 为空都会导致桥接拒绝启动。

合法字段清单：

- 顶层 `port`（可选，u16，默认 `8737`）：桥接监听端口。
- 顶层 `adapters`（必填，非空映射）：按适配器名声明前端能力边界。
- 每个适配器下的字段（全部使用 kebab-case 命名）：
  - `local-only`（可选，布尔，默认 `false`）：设为 `true` 时即使启动了 `--lan`，也只允许本机回环地址访问该适配器。
  - `thinking`（可选，布尔，默认 `true`）：是否向该适配器转发思考过程帧。
  - `tools`（可选，布尔，默认 `true`）：是否向该适配器转发工具调用相关帧。
  - `chunk`（可选，非负整数，默认 `0`）：单条文本帧的最大字符分片长度，`0` 表示不限制（IM 机器人可按平台字数上限设置，如 `4000`）。
  - `command`（可选，字符串）：外部适配器启动命令，填写后 `mypi --bridge` 会自动拉起该进程并在桥接退出时一并回收。
  - `forbid`（可选，字符串列表，默认 `[]`）：禁用清单，每项只接受 `kind` 或 `kind/name` 两层格式，且 `kind` 只能是 `call`、`post`、`subscribe` 之一（例如 `post/delete`、`post/default_model`、`subscribe`）。

示例：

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
