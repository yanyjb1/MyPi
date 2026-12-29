# Orchestra 编排器语法手册

编排器是 MyPi 的一个前端，只通过 `ui::session` 与 IPC 和后端对话。引擎只维护一个业务状态：当前回合号 `round`（从 0 开始），回合语义由外部 `judge` 定义。judge 是主动方，通过 stdin/stdout 一问一答调用引擎内置函数（`say`、`wake`、`log`、`next_round`、`probe`、`retry`、`stop`）；引擎不在角色间转发发言，探针按回合自动分叉。

启动：`mypi conduct <实验名>.orchestrator.yml|.orch.yml [--web] [--resume <dir>]`。

## 1. 文件与顶层字段

文件名以 `.orchestrator.yml` 或 `.orch.yml` 结尾，顶层必须同时含 `judge` 与 `roles`。

```yaml
judge: "python3 judge/judge.py"   # 必填，外部常驻脚本，在实验文件所在目录启动
max_rounds: 60                    # 可选，回合号到此结束，默认 60
concurrency: 16                   # 可选，全分支共享的最大在线会话数，默认 16
retries: 3                        # 可选，单次推理报错后的最大重试次数，默认 3
repeat: 1                         # 可选，每组 matrix 参数重复次数，默认 1
matrix:                           # 可选，参数矩阵笛卡尔积
  model: ["provider:a", "provider:b"]
```

## 2. 角色

`roles` 是按名字索引的映射。一个条目要么是具体角色（key 是具体名字），要么是模板（key 是品类名，带 `from` 或 `count`）。

具体角色字段：

```yaml
roles:
  陈明远:
    profile: probation-emp   # 必填，套用的 profile
    label: P1男·排版美化       # 必填，观察者看的展示名
    model: "{{model}}"       # 可选，provider:model_id
    vars:                    # 可选，只填 profile 系统提示词里的 {{...}} 占位符
      background: ...
  四号:
    human: true              # 可选，真人接管；为 true 时不得写 model
    label: 4号
```

- `profile`：必填（`human: true` 除外），该角色套用的 profile。
- `label`：必填，观战页与日志里显示的展示名。
- `model`：可选，`provider:model_id`；`human: true` 时为禁止项。
- `human`：可选，真人接管，仅支持单分支且须配合 `--web`。
- `vars`：可选且可空，值只喂 profile 系统提示词中的 `{{key}}`，不得塞 label、路径等无关内容。

模板字段（把一份定义批量展开成多个具体角色）：

```yaml
roles:
  试用新人:
    profile: probation-emp
    model: "{{model}}"
    from: data/newbies.csv   # 或下面二选一
  路人:
    profile: passerby
    count: 8
```

- `from`：CSV 路径（相对实验目录）。首行表头，其余为数据行；名为 `label` 的列逐行提供每个角色的 label，名为 `model` 的列（可选，非空时）逐行覆盖该角色的 model，其余列转成 `vars`。每个展开出的角色 key 为 `<品类名>_<行号>`。
- `count`：复制份数（≥1）。展开出 `<品类名>_<i>`，`vars` 自动含 `name`（即该 key）与 `index`（从 0 起）；`label` 按模板串 `{{index}}`/`{{name}}` 替换，缺省则用 key。
- 模板不得写 `human`，也不得同时写 `from` 与 `count`。

## 3. 探针

```yaml
probe:                     # 可选
  - at: [0, 3]            # 触发的回合号，非空
    when: before          # before | after，必填
    who: [陈明远, 试用新人]  # 角色名；模板品类名会展开为全部成员，非空
    times: 1              # 可选，默认 1，≥1
    ask:
      - 你现在的真实想法是什么？
```

第 0 回合的 `before` 探针在引擎发出 `start` 之前执行。

## 4. judge 通信协议

引擎启动 judge 时不注入任何环境变量；分支的随机种子、`max_rounds` 与 matrix 参数统一打包在 `start` 事件的 `params` 里，`roles` 按声明顺序携带每个角色的 `name`、`group`、`label`、`vars`。stdin/stdout 每行一个 JSON，调试信息写 stderr。

引擎发给 judge 的事件：

```json
{"event": "start", "round": 0, "roles": [{"name": "员工_0", "group": "员工", "label": "P1男·排版美化", "vars": {"name": "陈明远"}}, {"name": "老板", "group": "老板", "label": "部门负责人·HR"}], "params": {"model": "provider:a", "seed": 12345, "max_rounds": 7}}
{"event": "load", "state": {}}
{"event": "result", "call": "wake", "round": 2, "result": {"file": "/abs/path/to/events.jsonl", "replies": {"陈明远": {"offset": 1234, "len": 456}}}}
{"event": "end", "reason": "stop"}
```

judge 发给引擎的调用（`call` 必须是内置函数之一

```json
{"call": "wake", "args": {"陈明远": "天亮了，请发言。"}, "state": {"step": 1}}
```

内置函数：

- `say`：`{"to": "all" 或角色名, "text": "..."}`，把文本放进目标角色 inbox，不触发推理。
- `wake`：`{"角色名": "文本", ...}`，并行唤醒，返回 `{"file": "<分支 events.jsonl 路径>", "replies": {"角色名": {"offset": ..., "len": ...}}}`（按字节偏移与长度索引对应行，不内联全文）。
- `probe`：返回 `{"file": "<分支 probes.jsonl 路径>", "answers": {"角色名": [{"offset": ..., "len": ...}]}}`（按字节偏移与长度索引对应行）。
- `log`：`{"data": 任意 JSON}`，写入 `events.jsonl`。
- `next_round`：执行当前回合 `after` 探针、回合号加一、新回合 `before` 探针；到达 `max_rounds` 时直接发 `end`。
- `stop`：执行当前回合 `after` 探针，发 `end` 并关闭 judge stdin。
- `retry`：`{"role": "角色名"}`，把该角色最近一次成功唤醒的原始 prompt 原样重问一遍；先无损回退到该轮之前再重跑（旧回复留存在分叉），返回 `{"file": "<分支 events.jsonl 路径>", "replies": {"角色名": {"offset": ..., "len": ...}}}`。重问依据本次运行内的唤醒记录（仅存内存，进程重启后需先有新唤醒才能再次 retry）；若重问因推理重试耗尽而暂停，可 `--resume` 在同一条已回退的会话上续跑，回退只做一次、不会重复分叉。

## 5. 输出

默认在 `runs/<实验名>/`：`index.jsonl`（分支、参数、种子）、`<分支id>/events.jsonl`（时间线）、`<分支id>/probes.jsonl`（探针问答）、`<分支id>/checkpoint.json`（断点续跑状态）。
