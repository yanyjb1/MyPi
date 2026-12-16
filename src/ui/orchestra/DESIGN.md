# Orchestra 编排者设计与语法手册

## 1. 它是怎么工作的

编排者（`src/ui/orchestra/`）是 MyPi 的一个前端，和 TUI、Bridge 并列，只通过 `ui::session` 和 IPC 与后端对话。

核心运行方式：

- 启动命令：`mypi run <实验名>.orchestrator.yml`（加 `--web` 可启动内置本地 WebUI 观战与真人交互页面）
- 每个角色对应后端 SQLite 里的一个独立会话。
- 平时角色会话处于断开状态，后端会自动卸载内存；轮到某个角色发言时，编排者才带着记好的 `session_id` 新开连接发消息，后端自动从 SQLite 重新 `book` 进内存跑完这一轮，编排者收齐回复后立即断开。
- 所有实验分支共享一个全局并发池，同时在线的 IPC 连接数不超过 `concurrency`。
- 底层消息永远只有 `system` / `user` / `assistant`：A 说的话经过格式包装，作为 `user` 消息投进 B 的收件箱。
- 探针不改主线：在主线当前会话上问完探针问题后，立刻调用现有 `rewind` 接口分叉；原会话带着探针问答完整留在 SQLite 里，返回的干净分支接替成为主线会话。

### 模块分工

- `mod.rs`：只声明子模块与对外导出 `run`。
- `matrix.rs`：把 `matrix` 做笛卡尔积再乘以 `repeat`，做 `{{key}}` 替换（整值占位符保留原类型），并按 `repeat` 序号生成确定性随机种子。
- `spec.rs`：加载并校验 `.orchestrator.yml` 的结构与语义。
- `syntax.rs`：按行解析模型输出，区分 `@` 发言与心里话。
- `narrate.rs`：编译并判定定时（`at` / `every`）与正则触发（`when`）的静态旁白规则。
- `world.rs`：维护角色表、家庭/机构圈子、认识关系网、各角色收件箱、丢包抽签与消息投递渲染。
- `judge.rs`：管理外部长驻裁判子进程，每回合末通过 stdin/stdout 交换一行 JSON。
- `driver.rs`：封装 `ui::session` 的建会话、单轮对话与探针回滚分叉。
- `pool.rs`：跨分支共享的并发计数池。
- `log.rs`：写出 `index.jsonl`、`events.jsonl` 与 `probes.jsonl`。
- `run.rs`：串起分支并发、回合主循环、探针执行与结束判定。

### 一个回合（tick）的完整流转

主循环从 `tick = 0` 跑到 `tick = max_ticks`：

1. 开场（仅第 0 回合前）：自动把开场介绍放进每个角色的收件箱（可用顶层 `intro` 覆盖）。
2. 定时旁白：执行命中当前 `tick` 的 `at` 和 `every` 旁白规则，把消息或机构变动放进收件箱。
3. 决定本回合谁发言（快照阶段）：
   - 如果上一回合 `judge` 返回了 `wake` 名单，就只唤醒名单里的人。
   - 否则如果配置了顶层 `order`，就只唤醒 `order[tick % order.len()]` 这一个人。
   - 否则默认唤醒所有收件箱不为空的人。
   - 没被唤醒的人，收件箱里的消息原封不动继续攒着，直到下次轮到他时合并成一条 `user` 消息一次性喂给模型。
   - 收件箱合并顺序固定：先旁白，再按发送者名字排序。
4. 并发推理：被唤醒的角色并发调用模型（受全局 `concurrency` 限制），收集本回合所有回复。
5. 结算：
   - 按行解析 `@` 发言与心里话。
   - 校验发言权限、按 `drop` 概率抽签丢包、把合法消息投进下一回合的收件箱。
   - 不合法的 `@` 会在下一回合由旁白告知发送者。
   - 一条多 `@` 消息成功投递给 2 个及以上个人时，被 `@` 的人两两之间建立认识关系。
   - 执行本回合被触发的 `when` 正则旁白规则。
6. 外部裁判（若配置了 `judge`）：把当前 `tick`、本回合所有回复与当前圈子成员写成一行 JSON 喂给 `judge`，读取它回传的一行 JSON 指令并立即执行其中的 `leave` / `join` / `say`，记录下一回合的 `wake` 与是否 `stop`。
7. 落盘与探针：把本回合事件写入 `events.jsonl`；如果当前 `tick` 命中 `probe.at`，对目标角色执行探针并回滚分叉，写入 `probes.jsonl`。
8. 结束判定：
   - 到达 `max_ticks` 结束。
   - 若 `judge` 返回 `stop: true` 结束。
   - 若未配置 `judge`，且所有收件箱都空了、之后也没有定时旁白会再触发，则提前结束。

---

## 2. YAML 语法规则

文件名必须以 `.orchestrator.yml` 结尾，顶层必须同时包含 `mode` 和 `roles`。

### 顶层字段

```yaml
mode: tick                 # 必填，目前固定为 tick
max_ticks: 60              # 可选，默认 60，最大回合数
concurrency: 16            # 可选，默认 16，全分支共享的最大同时在线会话数
repeat: 1                  # 可选，默认 1，每组 matrix 参数重复跑几次
drop: 0                    # 可选，默认 0.0，范围 [0.0, 1.0]，消息随机丢包率
intro: "..."               # 可选，覆盖第 0 回合默认开场介绍模板
order: [A, B, C]           # 可选，静态顺序轮流发言名单
judge: "python3 judge.py"  # 可选，外部长驻裁判脚本命令（在实验文件所在目录启动）
```

### 角色（roles）

人名和圈子名共用同一个命名空间，不能重名，不能叫 `all`，也不能包含空白、`@`、`＠`、`:`、`：`。

```yaml
roles:
  一号:
    profile: werewolf                      # 可选，对应全局或 .mypi/profiles/<name>/
    model: hw:deepseek-v4.1-flash-1017     # 可选，格式 provider:model_id（采样参数在 models.yml 里配）
    card: cards/p1.md                      # 可选，身份卡文件路径（相对实验文件目录）
    title: 1号                             # 可选，公开称呼，圈子喊话时显示给听众
  四号:
    human: true                            # 可选，设为 true 时由终端真人接管，不经网关建会话（仅支持单分支）
    default_target: 聊天室                 # 可选，真人未写 @ 前缀时自动补全的默认发言目标
    title: 4号
```

建会话时，编排者会自动把 `name`（角色名）和 `card`（身份卡正文）作为模板变量传给后端，在 profile 的 `system.md` 里用 `{{name}}` 和 `{{card}}` 即可展开。

### 圈子（circles）与关系（knows）

圈子分两种 `kind`：

- `family`（家庭）：
  - 所有成员都可以 `@圈子名` 对全家喊话。
  - 成员之间默认两两认识。
  - 不能写 `speak`，成员永远不变，旁白不能对家庭做 `join` / `leave`。
- `org`（机构）：
  - 只有 `speak` 里列出的人可以 `@圈子名` 对全体成员喊话。
  - `speak` 里的人自动算作成员，不需要在 `members` 里重复写。
  - 成员之间默认互不认识。
  - 成员只能通过旁白或 `judge` 的 `join` / `leave` 增减；变动后本人和该机构的 `speak` 成员会自动收到通知。

```yaml
circles:
  狼队: { kind: family, members: [一号, 二号] }
  广场: { kind: org, speak: [一号, 二号, 三号], members: [四号] }

knows:
  - [三号, 四号]
```

### 说话语法（模型输出解析）

一行一条，规则极简：

- 去掉行首空格后，以 `@` 或全角 `＠` 开头的行是发言。
- 其余所有行都是心里话，不投递给任何人，但会留在角色自己的上下文并写入 `events.jsonl`。
- 写在一行中间的 `@` 不算发言。
- 多个目标可以连写：`@小芳 @王胡 你俩认识一下。`
- 目标和正文之间用空格、半角 `:` 或全角 `：` 分隔。
- 合法目标只有三种：认识的人（私聊）、自己的家庭、自己拥有 `speak` 权的机构。角色不能用 `@all`。

投递到听众收件箱的格式：

```text
[旁白] 天亮了。
[狼队 · 1号 一号] 今晚刀四号。
[广场 · 3号 三号] 我是预言家。
[小芳 → 你] 昨天发生了什么？
[赵秀才 → 你、阿Q] 你俩认识一下。
```

### 静态旁白（narrate）

每条规则至少需要一个触发条件（`at`、`every`、`when`）和至少一个动作（`say`、`join`、`leave`）：

```yaml
narrate:
  - every: 1
    to: all
    say: （片刻过去，当前第{{tick}}回合）
  - at: 5
    to: 广场
    say: 暴风雨来了。
  - when: { from: 一号, match: "预言家|查杀" }
    to: 三号
    say: 你注意到一号提到了预言家。
  - at: 10
    leave: { who: 四号, circle: 广场 }
    join: { who: 四号, circle: 旁观席 }
    to: 四号
    say: 你已被移出广场。
```

- `to` 可以是具体角色名、圈子名或 `all`（`all` 只有旁白能用）。
- `say` 里可用 `{{tick}}` 表示当前回合数。
- `when.from` 可省略，省略时匹配任意角色的发言正文；`when.match` 为正则表达式。

### 外部裁判协议（judge）

编排者在分支启动时拉起 `judge` 命令，并注入环境变量 `MYPI_BRANCH_ID` 和 `MYPI_SEED`。每回合结算后，双方按行交换 JSON：

编排者写入 stdin 的一行 JSON：

```json
{
  "tick": 3,
  "replies": [
    {
      "from": "一号",
      "raw": "先装好人。\n@广场 我是平民。",
      "thoughts": ["先装好人。"],
      "speeches": [{ "targets": ["广场"], "body": "我是平民。" }]
    }
  ],
  "circles": {
    "狼队": ["一号", "二号"],
    "广场": ["一号", "二号", "三号"]
  }
}
```

裁判写回 stdout 的一行 JSON（所有字段均可省略）：

```json
{
  "wake": ["二号"],
  "say": [{ "to": "all", "text": "下面请二号发言。" }],
  "join": [{ "who": "五号", "circle": "广场" }],
  "leave": [{ "who": "四号", "circle": "广场" }],
  "stop": false
}
```

- 裁判的 `stderr` 直接透传到终端，可以用来打印实时观战战报或调试日志。
- 裁判返回空行或 `{}` 表示不发任何指令，下一回合恢复默认唤醒行为。

### 探针（probe）

在指定回合主线结算完成后，对目标角色逐题逐次询问并立即 `rewind` 分叉：

```yaml
probe:
  at: [10, 20]
  who: [三号, 四号]
  times: 3
  ask:
    - 你现在最怀疑谁是狼人？
```

### 参数矩阵（matrix）与重复（repeat）

```yaml
repeat: 3
drop: "{{drop}}"
matrix:
  model: ["hw:deepseek-v4.1-flash-1017", "hw:other-model"]
  drop: [0, 0.2]
```

- `matrix` 的各个列表取笛卡尔积，再乘以 `repeat`，展开为多个平行分支。
- 如果字段的整个值恰好是 `"{{key}}"`，替换时保留原类型（如数字、布尔）；嵌在字符串里则做文本替换（可用于文件路径，例如 `cards/p1_{{style}}.md`）。
- 相同 `repeat` 序号在不同参数分支下共用同一个随机种子，方便控制变量对比。

### 输出文件

默认输出在当前工作目录下的 `runs/<实验名>/`：

- `runs/<实验名>/index.jsonl`：每行一个分支的参数、重复序号与随机种子。
- `runs/<实验名>/<分支id>/events.jsonl`：每行一个事件，`type` 分为 `message`、`relation`、`org` 三类。
- `runs/<实验名>/<分支id>/probes.jsonl`：每行一条探针记录，包含 `tick`、`who`、`question`、`attempt`、`answer`、`fork_session`（对应 SQLite 中保留的分叉会话 ID）。
