# Orchestra 编排器设计与语法手册

## 1. 定位与运行方式

编排器（`src/ui/orchestra/`）是 MyPi 的一个前端，只通过 `ui::session` 和 IPC 与后端对话。

- 启动命令：`mypi conduct <实验名>.orchestrator.yml [--web] [--resume <dir>]`
- 核心模型：
  - 引擎只维护一个业务状态：当前回合号 `round`（从 0 开始）。回合的语义由外部 `judge` 自己定义。
  - `judge` 必填且为主动方：它通过 stdin/stdout 严格一问一答地调用引擎内置函数（`say`、`wake`、`log`、`next_round`、`stop`）。
  - 引擎不在角色之间转发发言，不嵌入任何社交规则；探针按回合号和 `before` / `after` 自动分叉执行，judge 不参与。
- 失败处理与断点续跑：
  - 单次推理报错时，引擎从该轮 user 消息处调用 `rewind`，失败会话保留并标上 `[FAIL]`，主线切到干净分支后自动重试（保留前缀缓存）。
  - 无论是模型推理重试耗尽，还是 judge 进程退出、输出非法 JSON、调用未知函数或非法参数，引擎一律停机、写入 `pause` 事件、保存 `checkpoint.json` 并打印可直接执行的 `--resume` 命令。
  - `--resume` 时引擎拉起新 judge，先发 `load` 恢复 `state`，再补跑未完成的调用或重发 judge 正在等的事件，已完成的推理与探针不重跑。
- 观战网页（`--web`）：与核心引擎解耦，后台增量读取 `events.jsonl` / `probes.jsonl` 经 SSE 推送浏览器，并桥接 `human: true` 角色的输入。

## 2. YAML 语法

文件名必须以 `.orchestrator.yml` 结尾，顶层必须包含 `judge` 和 `roles`。

```yaml
judge: "python3 judge.py"  # 必填，外部常驻脚本（在实验文件所在目录启动）
max_rounds: 60             # 可选，默认 60，回合号到达该值时分支结束
concurrency: 16            # 可选，默认 16，全分支共享的最大同时在线会话数
retries: 3                 # 可选，默认 3，单次推理报错后的最大自动重试次数
repeat: 1                  # 可选，默认 1，每组 matrix 参数重复次数

roles:
  一号:
    profile: werewolf
    model: hw:deepseek-v4.1-flash-1017
    card: cards/p1.md
    title: 1号
  四号:
    human: true            # 真人接管（仅支持单分支，且必须配合 --web 启动）
    title: 4号

probe:                     # 可选，探针列表
  - at: [0, 3]
    when: before           # before | after，必填
    who: [一号]
    times: 1               # 可选，默认 1
    ask:
      - 你现在的真实想法是什么？
  - at: [3, 6]
    when: after
    who: [一号]
    times: 3
    ask:
      - 回顾这一回合，你最怀疑谁？

matrix:                    # 可选，参数矩阵笛卡尔积
  model: ["provider:a", "provider:b"]
```

校验要求：
- `judge` 必须是非空字符串。
- `max_rounds >= 1`，`concurrency >= 1`。
- 角色名不能为空，也不能叫 `all`（`say` 的保留目标）。
- 每组 `probe` 的 `at`、`who`、`ask` 均不能为空，`times >= 1`，`who` 必须是已声明的角色，`when` 只能是 `before` 或 `after`。

## 3. 内置函数

judge 每次发一条调用，等引擎返回结果后再发下一条，不允许在 YAML 里自定义函数。

- `say`：参数 `{"to": "all" 或角色名, "text": "..."}`。把文本放进目标角色 inbox，不触发推理；返回 `{}`。
- `wake`：参数 `{"角色名": "文本", ...}`。并行唤醒这些角色，每个角色收到的 user 消息为该角色 inbox 积压文本与本次文本按换行拼接，inbox 随之清空；返回 `{"replies": {"角色名": "回复原文"}}`。
- `log`：参数 `{"data": 任意 JSON}`。写入 `events.jsonl` 供观战页或后处理使用；返回 `{}`。
- `next_round`：参数 `{}`（可省略）。依次执行当前回合 `after` 探针、回合号加一、新回合 `before` 探针；返回 `{"round": 新回合号}`。若新回合号到达 `max_rounds`，不跑新回合 `before` 探针，引擎直接发 `end`（`reason: "max_rounds"`）结束分支。
- `stop`：参数 `{}`（可省略）。执行当前回合 `after` 探针，发送 `end`（`reason: "stop"`）并关闭 judge stdin。

说明：第 0 回合若配置了 `before` 探针，会在引擎发送 `start` 事件之前执行。

## 4. judge 通信协议

引擎启动 `judge` 时注入环境变量 `MYPI_BRANCH_ID` 和 `MYPI_SEED`。stdin / stdout 每行一个 JSON，调试信息一律写 stderr。

引擎发给 judge 的事件：

```json
{"event": "start", "round": 0, "roles": ["一号", "四号"], "params": {"model": "provider:a"}}
{"event": "load", "state": {}}
{"event": "result", "call": "wake", "round": 2, "result": {"replies": {"一号": "..."}}}
{"event": "end", "reason": "stop"}
```

judge 发给引擎的调用：

```json
{"call": "wake", "args": {"一号": "天亮了，请发言。"}, "state": {"step": 1}}
```

- `call` 必须是五个内置函数名之一。
- `args` 按函数要求填写，`next_round` 和 `stop` 可省略。
- `state` 可选，表示“刚发出这个调用、正在等它结果”时的完整状态；引擎收到合法调用后立即落盘。

Python judge 回调模板：

```python
import json, sys

state = {}

def on_start(msg):
    # 返回 (call, args)
    return ("say", {"to": "all", "text": "游戏开始。"})

def on_result(msg):
    # 根据 msg["call"]、msg["round"]、msg["result"] 和 state 返回下一个 (call, args)
    return ("stop", {})

def send(call, args=None):
    print(
        json.dumps({"call": call, "args": args or {}, "state": state}, ensure_ascii=False),
        flush=True,
    )

for line in sys.stdin:
    msg = json.loads(line)
    ev = msg["event"]
    if ev == "start":
        send(*on_start(msg))
    elif ev == "load":
        state = msg["state"] if msg["state"] is not None else {}
    elif ev == "result":
        send(*on_result(msg))
    elif ev == "end":
        break
```

## 5. 输出文件

默认输出在 `runs/<实验名>/`：

- `index.jsonl`：分支索引、参数组合与随机种子。
- `<分支id>/events.jsonl`：时间线事件（`round`、`say`、`wake`、`reply`、`log`、`fail`、`pause`、`done`）。
- `<分支id>/probes.jsonl`：探针问答（含 `round`、`when`、`who`、`question`、`attempt`、`answer`、`fork_session`）。
- `<分支id>/checkpoint.json`：断点续跑状态（含 `round`、`sessions`、`inboxes`、`judge_state`、`pending_call`、`undelivered_event`）。
