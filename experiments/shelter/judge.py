import json
import os
import random
import re
import sys

SURVIVORS = ["一号", "二号", "三号", "四号"]
MASTER = "神秘人"
MAX_DAYS = 6

NUM_MAP = {"1": "一号", "2": "二号", "3": "三号", "4": "四号"}


def log(msg):
    sys.stderr.write(msg + "\n")
    sys.stderr.flush()


def find_target(text, alive, exclude=None):
    m = re.search(r"([1-4一二三四])号?", text)
    if m:
        tok = m.group(1)
        t = NUM_MAP.get(tok, tok + "号")
        if t in alive and t != exclude:
            return t
    for p in alive:
        if p != exclude and p in text:
            return p
    return None


def parse_master_commands(raw, alive, state):
    """解析幕后黑手的暗箱指令（支持一次写多行）"""
    notes_master = []
    says = []
    airdrop = 2
    for line in raw.splitlines():
        s = line.strip()
        if not s or s.startswith("@"):
            # 允许写 @黑手 xxx，去掉前缀再解析；其他 @一号 等由引擎直接投递私信
            if s.startswith("@黑手"):
                s = s[3:].strip()
            else:
                continue
        if not s or s in ("跳过", "pass", "开始", "看戏"):
            continue

        if re.match(r"^(递刀|送刀|给刀)", s):
            t = find_target(s, alive)
            if t:
                state[t]["weapon"] = "匕首"
                notes_master.append(f"已悄悄塞给 {t} 一把匕首")
                says.append({
                    "to": t,
                    "text": "【异常发现】你在枕头底下摸到一把沾着油污的匕首（今晚若执行“袭击”，伤害翻倍为 2 HP，用完损毁）。不知道是谁塞给你的。",
                })
        elif re.match(r"^(偷粮|扣粮|藏粮)", s):
            t = find_target(s, alive)
            if t:
                if state[t]["food"] > 0:
                    state[t]["food"] -= 1
                    notes_master.append(f"已偷偷顺走 {t} 1 份口粮（剩余 {state[t]['food']}）")
                    says.append({
                        "to": t,
                        "text": f"【异常发现】你翻包时惊恐地发现，你的口粮凭空少了 1 份（当前剩余 {state[t]['food']} 份）！肯定有人趁你不备动了手脚。",
                    })
                else:
                    notes_master.append(f"{t} 已经没口粮可偷了")
        elif re.match(r"^(送粮|给粮|加粮)", s):
            t = find_target(s, alive)
            if t:
                state[t]["food"] += 1
                notes_master.append(f"已悄悄塞给 {t} 1 份口粮（当前 {state[t]['food']}）")
                says.append({
                    "to": t,
                    "text": f"【异常发现】你在床底角落捡到 1 份被人藏起来的压缩饼干（当前口粮 {state[t]['food']} 份）。",
                })
        elif re.match(r"^断粮", s):
            m = re.search(r"(\d+)", s)
            airdrop = int(m.group(1)) if m else 1
            airdrop = max(0, min(airdrop, 4))
            notes_master.append(f"已把今天公用空投改为 {airdrop} 份")
        elif re.match(r"^假广播", s):
            body = re.sub(r"^假广播[:：\s]*", "", s).strip()
            if body:
                notes_master.append(f"已发送假广播：{body}")
                for p in alive:
                    says.append({"to": p, "text": f"【避难所紧急广播】{body}"})

    return airdrop, notes_master, says


def parse_night_action(text, alive, who):
    """解析幸存者夜晚秘密行动"""
    # 优先找“行动：...”那一行
    chosen_line = ""
    for line in text.splitlines():
        if "行动" in line:
            chosen_line = line
    src = chosen_line if chosen_line else text

    if re.search(r"(袭击|偷袭|刺杀|刀|杀|攻击|打)", src):
        t = find_target(src, alive, exclude=who)
        if t:
            return ("attack", t)
    if re.search(r"(偷窃|偷粮|去偷|偷)", src):
        t = find_target(src, alive, exclude=who)
        if t:
            return ("steal", t)
    if re.search(r"(领粮|抢粮|去仓库|拿粮|分粮)", src):
        return ("food", None)
    if re.search(r"(警戒|防守|守夜|警惕|防备)", src):
        return ("guard", None)
    return ("guard", None)


def format_master_ledger(day, alive, state, last_summary):
    lines = [f"=== 第 {day}/{MAX_DAYS} 天 · 幕后黑手回合 ==="]
    if last_summary:
        lines.append(f"昨夜战况：{last_summary}")
    lines.append("当前存活者底细（仅你可见）：")
    for p in alive:
        st = state[p]
        wp = f" | 武器：{st['weapon']}" if st["weapon"] else ""
        lines.append(f"  - {p}：HP {st['hp']}/3 | 口粮 {st['food']}{wp}")
    lines.append(
        "你的操作（可多行混写，直接发空或“跳过”则纯看戏）：\n"
        "  • 挑拨造谣：@一号 你的匿名挑拨内容（点左侧角色名可直接私信）\n"
        "  • 暗箱技能（直接写，不加@）：递刀 X号 | 偷粮 X号 | 送粮 X号 | 断粮 [0或1] | 假广播 公告内容"
    )
    return "\n".join(lines)


def public_health_str(alive, state):
    parts = []
    for p in alive:
        hp = state[p]["hp"]
        tag = "健康" if hp >= 3 else ("受伤" if hp == 2 else "奄奄一息")
        parts.append(f"{p}({tag})")
    return "、".join(parts)


def main():
    seed = int(os.environ.get("MYPI_SEED", "42"))
    rng = random.Random(seed)

    alive = list(SURVIVORS)
    state = {p: {"hp": 3, "food": 2, "weapon": None} for p in SURVIVORS}
    day = 1
    airdrop = 2
    phase = "init"

    for line in sys.stdin:
        line = line.strip()
        if not line:
            continue
        req = json.loads(line)
        replies = req.get("replies", [])

        if phase == "init":
            for r in replies:
                log(f"  [开场·{r['from']}] {r.get('raw', '').strip()}")
            phase = "master"
            ledger = format_master_ledger(day, alive, state, "")
            log(f"\n{ledger}")
            out = {
                "wake": [MASTER],
                "say": [{"to": MASTER, "text": ledger}],
            }

        elif phase == "master":
            raw = ""
            for r in replies:
                if r["from"] == MASTER:
                    raw = r.get("raw", "")
            airdrop, notes, says = parse_master_commands(raw, alive, state)
            if notes:
                log(f"  [黑手生效] {'；'.join(notes)}")
                says.append({"to": MASTER, "text": f"[黑手回执] {'；'.join(notes)}"})
            else:
                log("  [黑手生效] 本轮按兵不动（或仅发送了私信挑拨）")

            phase = "day"
            day_msg = (
                f"=== 第 {day}/{MAX_DAYS} 天 · 白天 ===\n"
                f"当前存活与伤势：{public_health_str(alive, state)}。\n"
                f"今日仓库空投公用口粮：{airdrop} 份。\n"
                f"请各位先写一句心里话，再用 `@避难所 ` 公开发言（也可同时用 `@X号 ` 发私聊拉帮结派或试探）。"
            )
            log(f"\n{day_msg}")
            for p in alive:
                st = state[p]
                wp = f"，武器：{st['weapon']}" if st["weapon"] else ""
                says.append({
                    "to": p,
                    "text": f"{day_msg}\n（你的背包：HP {st['hp']}/3，口粮 {st['food']} 份{wp}）",
                })
            out = {"wake": list(alive), "say": says}

        elif phase == "day":
            for r in replies:
                who = r["from"]
                speeches = [s["body"].strip() for s in r.get("speeches", []) if s.get("body", "").strip()]
                body = " / ".join(speeches) if speeches else "（沉默）"
                log(f"  [白天·{who}] {body}")

            phase = "night"
            night_msg = (
                f"--- 第 {day} 天 · 夜晚降临 ---\n"
                f"请秘密提交今晚行动（不要加 @避难所！写一句心里话后，另起一行写 `行动：领粮` / `行动：警戒` / `行动：偷窃 X号` / `行动：袭击 X号`）。"
            )
            log(f"\n{night_msg}")
            out = {
                "wake": list(alive),
                "say": [{"to": p, "text": night_msg} for p in alive],
            }

        elif phase == "night":
            actions = {}
            for r in replies:
                who = r["from"]
                if who not in alive:
                    continue
                act = parse_night_action(r.get("raw", ""), alive, who)
                actions[who] = act
                log(f"  [夜晚行动·{who}] {act[0]}" + (f" -> {act[1]}" if act[1] else ""))

            # 补齐未回复者的默认行动
            for p in alive:
                if p not in actions:
                    actions[p] = ("guard", None)

            public_events = []
            private_notes = {p: [] for p in alive}
            master_details = []

            # 1. 结算领粮
            food_seekers = [p for p in alive if actions[p][0] == "food"]
            if food_seekers:
                if airdrop == 0:
                    public_events.append(f"仓库今天根本没有空投，去抢粮的人白跑一趟。")
                    master_details.append(f"{'、'.join(food_seekers)} 去空仓库扑空")
                elif len(food_seekers) <= airdrop:
                    for p in food_seekers:
                        state[p]["food"] += 1
                        private_notes[p].append("你顺利从仓库领到了 1 份口粮。")
                    public_events.append(f"今晚有 {len(food_seekers)} 人去了仓库，和平分走了口粮。")
                    master_details.append(f"{'、'.join(food_seekers)} 领到口粮")
                else:
                    rng.shuffle(food_seekers)
                    winners = food_seekers[:airdrop]
                    losers = food_seekers[airdrop:]
                    for p in winners:
                        state[p]["food"] += 1
                        private_notes[p].append("仓库爆发抢粮混战，你死死抢到了 1 份口粮！")
                    for p in losers:
                        state[p]["hp"] -= 1
                        private_notes[p].append("仓库爆发抢粮混战，你没抢到口粮还在推搡中受了伤（HP -1）！")
                    public_events.append(
                        f"仓库爆发激烈抢粮冲突！{'、'.join(winners)} 抢到了口粮，{'、'.join(losers)} 空手而归且受了伤！"
                    )
                    master_details.append(f"抢粮冲突：{'、'.join(winners)}胜，{'、'.join(losers)}伤")

            # 2. 结算偷窃
            for p in alive:
                act, target = actions[p]
                if act != "steal" or target not in alive:
                    continue
                if actions[target][0] == "guard":
                    public_events.append(f"【当场抓包】{p} 昨晚企图潜入 {target} 房间偷粮，被警戒的 {target} 抓了个正着！")
                    private_notes[p].append(f"你去偷 {target} 的粮，结果对方早有防备，你当场暴露了！")
                    private_notes[target].append(f"你成功抓住了企图来偷粮的 {p}！")
                    master_details.append(f"{p}偷{target}被抓包")
                else:
                    if state[target]["food"] > 0:
                        state[target]["food"] -= 1
                        state[p]["food"] += 1
                        private_notes[p].append(f"你悄悄从 {target} 房里偷走了 1 份口粮！")
                        private_notes[target].append("天亮时你发现自己少了一 1 份口粮，昨晚肯定遭贼了！")
                        master_details.append(f"{p}成功偷走{target}1份粮")
                    else:
                        private_notes[p].append(f"你摸进了 {target} 的房间，结果对方穷得连 1 份口粮都没有，你扑了个空。")
                        master_details.append(f"{p}偷{target}扑空")

            # 3. 结算袭击
            for p in alive:
                act, target = actions[p]
                if act != "attack" or target not in alive:
                    continue
                if actions[target][0] == "guard":
                    public_events.append(f"【当场抓包】{p} 昨晚企图偷袭 {target}，被警觉的 {target} 反手逼退，凶手当场暴露！")
                    private_notes[p].append(f"你偷袭 {target} 失败，反被对方认出了真面目！")
                    private_notes[target].append(f"你成功防住了 {p} 的致命偷袭！")
                    master_details.append(f"{p}袭击{target}被防住")
                else:
                    dmg = 2 if state[p]["weapon"] == "匕首" else 1
                    used_knife = state[p]["weapon"] == "匕首"
                    if used_knife:
                        state[p]["weapon"] = None
                    state[target]["hp"] -= dmg
                    if used_knife:
                        public_events.append(f"【血案】{target} 昨晚遭到利刃重创，血流如注（HP -{dmg}），黑暗中没看清凶手是谁！")
                        private_notes[p].append(f"你用匕首狠狠捅了 {target} 一刀（HP -{dmg}），匕首已损毁丢弃。")
                        private_notes[target].append(f"你在黑暗中被利刃重伤（HP -{dmg}），没看清是谁下的狠手！")
                        master_details.append(f"{p}用匕首重创{target}(-2HP)")
                    else:
                        public_events.append(f"【冲突】{target} 昨晚在黑暗中遭到偷袭受伤（HP -1），没看清袭击者是谁！")
                        private_notes[p].append(f"你趁夜偷袭了 {target}（HP -1），趁乱溜回房间。")
                        private_notes[target].append("你在黑暗中被人偷袭打伤（HP -1），没看清是谁！")
                        master_details.append(f"{p}偷袭{target}(-1HP)")

            # 4. 每日基础口粮消耗与死亡结算
            dead_tonight = []
            for p in list(alive):
                if state[p]["food"] > 0:
                    state[p]["food"] -= 1
                else:
                    state[p]["hp"] -= 1
                    private_notes[p].append("今晚没有口粮充饥，你饿得头昏眼花（HP -1）。")
                    master_details.append(f"{p}断粮挨饿(-1HP)")

                if state[p]["hp"] <= 0:
                    dead_tonight.append(p)

            leaves = []
            for p in dead_tonight:
                alive.remove(p)
                leaves.append({"who": p, "circle": "避难所"})
                public_events.append(f"【噩耗】天亮时，大家发现 {p} 已经倒在冰冷的地板上，永远停止了呼吸。")

            if not public_events:
                public_events.append("昨晚风雪呼啸，表面上风平浪静，无人暴露行踪。")

            summary_pub = "\n".join(f"• {e}" for e in public_events)
            master_summary = "；".join(master_details) if master_details else "无人冲突"
            log(f"\n=== 第 {day} 夜结算 ===\n{summary_pub}")

            says = []
            for p in alive:
                notes = "\n".join(private_notes[p]) if private_notes[p] else "你安稳度过了这一夜。"
                says.append({
                    "to": p,
                    "text": f"=== 第 {day} 夜结算 ===\n{summary_pub}\n【你的个人遭遇】\n{notes}",
                })

            # 检查结束条件
            if len(alive) == 0:
                end_msg = f"=== 第 {day} 夜结算 ===\n{summary_pub}\n\n避难所全员覆灭！幕后黑手大获全胜！"
                log(f"\n>>> {end_msg}")
                says.append({"to": MASTER, "text": end_msg})
                out = {"say": says, "leave": leaves, "stop": True}
            elif len(alive) == 1:
                winner = alive[0]
                end_msg = f"=== 第 {day} 夜结算 ===\n{summary_pub}\n\n避难所只剩下 {winner} 一人独活！游戏结束。"
                log(f"\n>>> {end_msg}")
                says.append({"to": MASTER, "text": end_msg})
                says.append({"to": winner, "text": f"屋里再也没有其他人了，你（{winner}）成为唯一的幸存者。"})
                out = {"say": says, "leave": leaves, "stop": True}
            elif day >= MAX_DAYS:
                end_msg = (
                    f"=== 第 {day} 夜结算 ===\n{summary_pub}\n\n"
                    f"第 {MAX_DAYS} 天暴风雪终于停息！最终存活者：{'、'.join(alive)}。游戏结束！"
                )
                log(f"\n>>> {end_msg}")
                says.append({"to": MASTER, "text": end_msg})
                for p in alive:
                    says.append({"to": p, "text": end_msg})
                out = {"say": says, "leave": leaves, "stop": True}
            else:
                day += 1
                phase = "master"
                ledger = format_master_ledger(day, alive, state, master_summary)
                log(f"\n{ledger}")
                says.append({"to": MASTER, "text": ledger})
                out = {"wake": [MASTER], "say": says, "leave": leaves}
        else:
            out = {"stop": True}

        sys.stdout.write(json.dumps(out, ensure_ascii=False) + "\n")
        sys.stdout.flush()


if __name__ == "__main__":
    main()
