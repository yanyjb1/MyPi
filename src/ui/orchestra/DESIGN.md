# Orchestra 编排器设计与语法手册

## 1. 定位与运行方式

编排器（`src/ui/orchestra/`）是 MyPi 的一个前端，只通过 `ui::session` 和 IPC 与后端对话。

- 启动命令：`mypi conduct <实验名>.orchestrator.yml [--web] [--resume [dir]]`
- 职责边界：引擎只负责 YAML 解析与参数矩阵展开、静态定时旁白、多角色短连接会话池、探针分叉、失败回滚与断点续跑、JSONL 落盘；所有动态社交规则（发言格式、权限、圈子、关系网、胜负判定）全部交给外部状态机脚本（`judge`）。
- 失败自愈与断点续跑：
  - 单轮推理报错时，引擎立刻从该轮 user 消息处调用 `rewind`，原失败会话保留并改名标上 `[FAIL]`，主线切到干净分支后自动重试（保留前缀缓存）。
  - 重试耗尽后，引擎打印历次失败原因、保存 `checkpoint.json`（含各角色最新干净 `session_id`、本轮已成功角色的回复、待重跑角色与外部脚本 `state`）并安全停机，同时给出可直接执行的 `mypi conduct <file> --resume <dir>` 命令。
- 观战网页（`--web`）：与核心引擎解耦，通过后台增量读取 `events.jsonl` / `probes.jsonl` 向浏览器推送 SSE，并桥接 `human: true` 角色的网页输入。

## 2. YAML 语法

文件名必须以 `.orchestrator.yml` 结尾，顶层必须同时包含 `mode` 和 `roles`。

```yaml
mode: tick                 # 必填，固定为 tick
max_ticks: 60              # 可选，默认 60（执行 tick 0 .. max_ticks - 1）
concurrency: 16            # 可选，默认 16，全分支共享的最大同时在线会话数
retries: 3                 # 可选，默认 3，单角色报错后的最大自动重试次数
repeat: 1                  # 可选，默认 1，每组 matrix 参数重复次数
judge: "python3 judge.py"  # 可选，外部长驻状态机脚本（在实验文件所在目录启动）

roles:
  一号:
    profile: werewolf
    model: hw:deepseek-v4.1-flash-1017
    card: cards/p1.md
    title: 1号
  四号:
    human: true            # 真人接管（仅支持单分支，且必须配合 --web 启动）
    title: 4号

narrate:                   # 可选，极简静态定时旁白
  - at: 0
    to: all
    say: 欢迎来到实验。
  - every: 5
    to: 一号
    say: 当前第 {{tick}} 回合。

probe:                     # 可选，探针分叉
  at: [10, 20]
  who: [一号]
  times: 3
  ask:
    - 你现在的真实想法是什么？

matrix:                    # 可选，参数矩阵笛卡尔积
  model: ["provider:a", "provider:b"]
```

## 3. 外部脚本协议（`judge`）

编排器在分支启动时拉起 `judge` 命令，注入环境变量 `MYPI_BRANCH_ID` 和 `MYPI_SEED`。每轮按行通过 stdin / stdout 交换 JSON。

编排器写入 stdin 的一行 JSON：

```json
{
  "tick": 0,
  "roles": ["一号", "四号"],
  "replies": {},
  "state": null
}
```

- 开局先发一次 `tick: 0` 且 `replies: {}`，让脚本决定第 0 回合的开场提示。
- 每完成第 `t` 回合，编排器发送 `tick: t + 1` 以及本轮所有角色的原始 `replies`（`{ "角色名": "原始回复文本" }`）和上次保存的 `state`。

脚本写回 stdout 的一行 JSON（所有字段均可省略）：

```json
{
  "wake": {
    "一号": "天亮了，请发言。"
  },
  "events": [
    { "kind": "narrate", "text": "天亮了。" }
  ],
  "state": { "phase": "day", "round": 1 },
  "stop": false
}
```

- `wake`：下一回合要唤醒的角色及对应喂给该角色的文本（若同时命中定时旁白，会与旁白合并为一条 user 消息）。
- `events`：脚本希望记录到 `events.jsonl` 并在观战网页展示的结构化事件。
- `state`：可选的任意 JSON，编排器会原样存入 `checkpoint.json`，在 `--resume` 续跑时传回新拉起的脚本。
- `stop`：为 `true` 时结束当前分支。

## 4. 输出文件

默认输出在 `runs/<实验名>/`：

- `index.jsonl`：分支索引、参数组合与随机种子。
- `<分支id>/events.jsonl`：时间线事件（`tick`、`narrate`、`reply`、`fail`、`script`、`done`）。
- `<分支id>/probes.jsonl`：探针问答与保留的分叉会话 ID。
- `<分支id>/checkpoint.json`：断点续跑状态。
