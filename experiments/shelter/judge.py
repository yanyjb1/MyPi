import json
import os
import random
import re
import sys

SURVIVORS = ["一号", "二号", "三号", "四号"]
MASTER = "神秘人"
MAX_DAYS = 6

NUM_MAP = {"1": "一号", "2": "二号", "3": "三号", "4": "四号"}
PUBLIC_TAGS = ("避难所", "公屏", "大厅", "所有人", "全员")


def log(msg):
    sys.stderr.write(msg + "\n")
    sys.stderr.flush()


def normalize_role(token, alive, exclude=None):
    token = token.strip().lstrip("@")
    m = re.match(r"^([1-4一二三四])号?$", token)
    if m:
        raw = m.group(1)
        role = NUM_MAP.get(raw, raw + "号")
        if role in alive and role != exclude:
            return role
    if token in alive and token != exclude:
        return token
    return None


def find_target(text, alive, exclude=None):
    for m in re.finditer(r"([1-4一二三四])号", text):
        tok = m.group(1)
        role = NUM_MAP.get(tok, tok + "号")
        if role in alive and role != exclude:
            return role
    for m in re.finditer(r"(?:^|[\s@：:])([1-4])(?=$|[\s，。！？,.:：])", text):
        role = NUM_MAP.get(m.group(1))
        if role in alive and role != exclude:
            return role
    for p in alive:
        if p != exclude and p in text:
            return p
    return None


def strip_md(s):
    return re.sub(r"[`*_~]+", "", s).strip()


def parse_day_reply(raw, alive, who):
    """解析幸存者白天回复：提取公屏发言与私聊（忽略第一行心里话）。"""
    publics = []
    whispers = []
    plain_lines = []

    for line in raw.splitlines():
        s = line.strip()
        if not s:
            continue
        m = re.match(r"^@([^\s:：]+)[:：\s]*(.*)$", s)
        if m:
            tag = strip_md(m.group(1))
            body = m.group(2).strip()
            if not body:
                continue
            if tag in PUBLIC_TAGS:
                publics.append(body)
                continue
            target = normalize_role(tag, alive, exclude=who)
            if target:
                whispers.append((target, body))
                continue
        plain_lines.append(s)

    # 容错：若模型忘了写 @避难所 且没有发私聊，把第一行心里话之后的文本当作公屏发言
    if not publics and not whispers and len(plain_lines) >= 2:
        publics.append(" ".join(plain_lines[1:]))

    return publics, whispers


def parse_master_commands(raw, alive, stats):
    """解析幕后黑手暗箱操作与匿名无线电私信。"""
    airdrop = 2
    blackout = False
    notes = []
    radios = []
    broadcasts = []
    sabotage = {p: [] for p in alive}

    for line in raw.splitlines():
        s = line.strip()
        if not s or s in ("跳过", "pass", "开始", "看戏"):
            continue

        # 匿名无线电：@X号 内容
        m_radio = re.match(r"^@([^\s:：]+)[:：\s]+(.+)$", s)
        if m_radio:
            tag = strip_md(m_radio.group(1))
            body = m_radio.group(2).strip()
            if tag == "黑手":
                s = body
            else:
                target = normalize_role(tag, alive)
                if target and body:
                    radios.append((target, body))
                    notes.append(f"已向 {target} 发送匿名无线电")
                continue

        if re.match(r"^(递刀|送刀|给刀)", s):
            t = find_target(s, alive)
            if t:
                stats[t]["weapon"] = "匕首"
                notes.append(f"已悄悄塞给 {t} 一把匕首")
                sabotage[t].append(
                    "【诡异发现】你掀开枕头时浑身一僵——底下不知何时多了一把沾着陈年暗红油污的旧匕首，冰冷刺骨，像是前一批死在这里的人留下的（今晚若执行“袭击”，伤害翻倍为 2 HP，用完损毁）。"
                )
        elif re.match(r"^(偷粮|扣粮|藏粮)", s):
            t = find_target(s, alive)
            if t:
                if stats[t]["food"] > 0:
                    stats[t]["food"] -= 1
                    notes.append(f"已顺走 {t} 1 份口粮（剩余 {stats[t]['food']}）")
                    sabotage[t].append(
                        f"【诡异发现】你翻包时心头一凉，口粮凭空少了 1 份（当前剩余 {stats[t]['food']} 份），床边只留下一道湿冷的拖痕……是屋里有人下手，还是那东西干的？"
                    )
                else:
                    notes.append(f"{t} 已经没有口粮可偷")
        elif re.match(r"^(送粮|给粮|加粮)", s):
            t = find_target(s, alive)
            if t:
                stats[t]["food"] += 1
                notes.append(f"已悄悄塞给 {t} 1 份口粮（当前 {stats[t]['food']}）")
                sabotage[t].append(
                    f"【诡异发现】你在墙角结霜的暗格里摸到 1 份沾满灰尘的压缩饼干（当前口粮 {stats[t]['food']} 份），像是谁刻意摆在那里的。"
                )
        elif re.match(r"^断粮", s):
            m_num = re.search(r"(\d+)", s)
            airdrop = max(0, min(int(m_num.group(1)) if m_num else 1, 4))
            notes.append(f"今日仓库空投已暗中改为 {airdrop} 份")
        elif re.match(r"^停电", s):
            blackout = True
            notes.append("已设定今晚暗中拉闸停电（全员警戒将失效）")
        elif re.match(r"^假广播", s):
            body = re.sub(r"^假广播[:：\s]*", "", s).strip()
            if body:
                broadcasts.append(body)
                notes.append(f"已发送假广播：{body}")

    return airdrop, blackout, notes, radios, broadcasts, sabotage


def parse_night_action(raw, alive, who):
    """优先解析 `行动：...` 指令行，避免被心里话里的词误触发。"""
    candidates = []
    for line in raw.splitlines():
        clean = strip_md(line)
        if not clean:
            continue
        m = re.search(r"行动[:：\s]+(.+)$", clean)
        if m:
            candidates.append(m.group(1).strip())

    if not candidates:
        non_empty = [strip_md(x) for x in raw.splitlines() if strip_md(x)]
        if non_empty:
            candidates.append(non_empty[-1])

    for src in reversed(candidates):
        if re.search(r"(袭击|偷袭|刺杀|刀|杀|攻击)", src):
            t = find_target(src, alive, exclude=who)
            if t:
                return ("attack", t)
            return ("invalid", "你想发动袭击，但没指定有效的存活目标，只能退回房间警戒。")
        if re.search(r"(偷窃|偷粮|去偷|偷)", src):
            t = find_target(src, alive, exclude=who)
            if t:
                return ("steal", t)
            return ("invalid", "你想潜入偷粮，但没指定有效的存活目标，只能退回房间警戒。")
        if re.search(r"(领粮|抢粮|仓库|拿粮|分粮)", src):
            return ("food", None)
        if re.search(r"(警戒|防守|守夜|警惕|防备)", src):
            return ("guard", None)

    return ("guard", None)


def public_health_str(alive, stats):
    parts = []
    for p in alive:
        hp = stats[p]["hp"]
        tag = "健康" if hp >= 3 else ("受伤" if hp == 2 else "濒危")
        parts.append(f"{p}({tag})")
    return "、".join(parts)


def build_status_rows(alive, stats):
    rows = []
    for p in SURVIVORS:
        st = stats[p]
        rows.append({
            "name": p,
            "alive": p in alive,
            "hp": st["hp"],
            "max_hp": 3,
            "food": st["food"],
            "weapon": st["weapon"],
        })
    return rows


def format_master_ledger(day, alive, stats, last_summary):
    lines = [f"第 {day}/{MAX_DAYS} 天 · 幕后黑手回合"]
    if last_summary:
        lines.append(f"昨夜情报：{last_summary}")
    lines.append("当前存活者底细：")
    for p in alive:
        st = stats[p]
        wp = f" | 武器：{st['weapon']}" if st["weapon"] else ""
        lines.append(f"  - {p}：HP {st['hp']}/3 | 口粮 {st['food']}{wp}")
    lines.append(
        "可用指令（可多行混写，留空或写“跳过”则按兵不动）：\n"
        "  @X号 挑拨内容（匿名无线电私信）\n"
        "  递刀 X号 | 偷粮 X号 | 送粮 X号 | 断粮 [0-4] | 停电 | 假广播 公告内容"
    )
    return "\n".join(lines)


def init_state():
    return {
        "phase": "opening",
        "day": 1,
        "alive": list(SURVIVORS),
        "stats": {p: {"hp": 3, "food": 2, "weapon": None} for p in SURVIVORS},
        "airdrop": 2,
        "blackout": False,
        "last_summary": "",
        "inbox": {p: [] for p in SURVIVORS},
    }


def make_rng(seed, day, tick):
    return random.Random(f"{seed}:{day}:{tick}")


def drain_inbox(st, role):
    items = st["inbox"].get(role, [])
    st["inbox"][role] = []
    return "\n".join(items)


def step_state(st, tick, replies, seed):
    phase = st["phase"]
    day = st["day"]
    alive = st["alive"]
    stats = st["stats"]
    events = []
    wake = {}
    stop = False

    if phase == "opening":
        opening_text = (
            "极寒暴风雪彻底封死了这座荒废多年的山脊避难所。传闻几年前也曾有一伙人被困于此，最终在饥寒与猜忌中自相残杀、无一生还，防爆门内侧至今留着渗人的抓痕。\n"
            "如今四名幸存者（一号~四号）再次被锁在同一屋檐下，每人仅有 3 点生命与 2 份口粮，仓库每天只空投 2 份公用口粮。\n"
            "他们不知道监控室阴影里还藏着你——对他们而言，这里只有肆虐的风雪，和挥之不去的冤魂传闻。"
        )
        events.append({
            "kind": "phase",
            "label": "DAY 0 · 暴风雪封门",
            "text": opening_text,
            "visible_to": ["all"],
        })
        prompt = (
            "暴风雪彻底封死了防爆门，门板上还留着几年前那伙自相残杀的遇难者抓出的暗红血痕，空气里弥漫着铁锈与霉味。\n"
            "请先写一行你最真实的心里话，再另起一行用 `@避难所 ` 向屋里其他人简短报个到、亮明态度（1~3 句）。"
        )
        for p in alive:
            wake[p] = prompt
        st["phase"] = "intro"

    elif phase == "intro":
        hall_lines = []
        for p in alive:
            raw = replies.get(p, "")
            publics, whispers = parse_day_reply(raw, alive, p)
            for body in publics:
                hall_lines.append(f"{p}：{body}")
                events.append({
                    "kind": "public",
                    "from": p,
                    "text": body,
                    "visible_to": ["all"],
                })
            for target, body in whispers:
                st["inbox"][target].append(f"【私聊·{p} 对你说】{body}")
                events.append({
                    "kind": "whisper",
                    "from": p,
                    "to": target,
                    "text": body,
                    "visible_to": [p, target],
                })
        if hall_lines:
            digest = "【开场公屏对话】\n" + "\n".join(hall_lines)
            for p in alive:
                st["inbox"][p].append(digest)

        st["phase"] = "master"
        ledger = format_master_ledger(day, alive, stats, "")
        events.append({
            "kind": "ledger",
            "label": f"DAY {day}/{MAX_DAYS} · 黑手账本",
            "text": ledger,
            "status": build_status_rows(alive, stats),
            "visible_to": [MASTER],
        })
        wake[MASTER] = ledger

    elif phase == "master":
        raw = replies.get(MASTER, "")
        airdrop, blackout, notes, radios, broadcasts, sabotage = parse_master_commands(
            raw, alive, stats
        )
        st["airdrop"] = airdrop
        st["blackout"] = blackout

        for target, body in radios:
            st["inbox"][target].append(
                f"【老旧无线电电流低语】早已断线的对讲机突然亮起幽绿微光，滋滋杂音里飘出一句阴冷的低语：“{body}”"
            )
            events.append({
                "kind": "radio",
                "from": MASTER,
                "to": target,
                "text": body,
                "visible_to": [MASTER, target],
            })
        for body in broadcasts:
            for p in alive:
                st["inbox"][p].append(f"【走廊广播电流声】尘封的墙角喇叭突然刺啦作响，回荡起一段失真的声音：{body}")
            events.append({
                "kind": "broadcast",
                "label": "避难所紧急广播",
                "text": body,
                "visible_to": ["all"],
            })
        for p, items in sabotage.items():
            st["inbox"][p].extend(items)

        receipt = "；".join(notes) if notes else "本轮按兵不动，静观其变。"
        events.append({
            "kind": "receipt",
            "label": "黑手行动回执",
            "text": receipt,
            "visible_to": [MASTER],
        })
        log(f"  [Day {day} 黑手] {receipt}")

        st["phase"] = "day"
        day_banner = (
            f"当前存活与伤势：{public_health_str(alive, stats)}。\n"
            f"今日仓库空投公用口粮：{airdrop} 份。"
        )
        events.append({
            "kind": "phase",
            "label": f"DAY {day}/{MAX_DAYS} · 白天对峙",
            "text": day_banner,
            "visible_to": ["all"],
        })
        for p in alive:
            inbox_text = drain_inbox(st, p)
            st_p = stats[p]
            wp = f"，武器：{st_p['weapon']}" if st_p["weapon"] else ""
            parts = []
            if inbox_text:
                parts.append(inbox_text)
            parts.append(
                f"=== 第 {day}/{MAX_DAYS} 天 · 白天 ===\n"
                f"{day_banner}\n"
                f"你的状态：HP {st_p['hp']}/3，口粮 {st_p['food']} 份{wp}。\n"
                f"请先写一行心里话，再另起一行用 `@避难所 ` 公开发言（也可另起一行用 `@X号 ` 发私聊）。"
            )
            wake[p] = "\n\n".join(parts)

    elif phase == "day":
        hall_lines = []
        for p in alive:
            raw = replies.get(p, "")
            publics, whispers = parse_day_reply(raw, alive, p)
            for body in publics:
                hall_lines.append(f"{p}：{body}")
                events.append({
                    "kind": "public",
                    "from": p,
                    "text": body,
                    "visible_to": ["all"],
                })
            for target, body in whispers:
                st["inbox"][target].append(f"【私聊·{p} 对你说】{body}")
                events.append({
                    "kind": "whisper",
                    "from": p,
                    "to": target,
                    "text": body,
                    "visible_to": [p, target],
                })
            log(f"  [Day {day} 白天·{p}] 公屏 {len(publics)} 条 / 私聊 {len(whispers)} 条")

        hall_digest = (
            "【白天公屏讨论】\n" + "\n".join(hall_lines)
            if hall_lines
            else "【白天公屏讨论】白天屋里死一般寂静，没人公开发言。"
        )

        st["phase"] = "night"
        events.append({
            "kind": "phase",
            "label": f"DAY {day}/{MAX_DAYS} · 夜晚行动",
            "text": "夜幕降临，暴风雪拍打着钢门。幸存者们各自退回房间，暗中决定今晚的去向……",
            "visible_to": ["all"],
        })
        night_guide = (
            f"--- 第 {day}/{MAX_DAYS} 天 · 夜晚降临 ---\n"
            f"请秘密提交今晚行动（不要用 @避难所！第一行写心里话，另起一行写以下之一）：\n"
            f"  行动：领粮 | 行动：警戒 | 行动：偷窃 X号 | 行动：袭击 X号"
        )
        for p in alive:
            priv = drain_inbox(st, p)
            parts = [hall_digest]
            if priv:
                parts.append(priv)
            parts.append(night_guide)
            wake[p] = "\n\n".join(parts)

    elif phase == "night":
        rng = make_rng(seed, day, tick)
        actions = {}
        private_notes = {p: [] for p in alive}
        public_events = []
        master_details = []

        for p in alive:
            act, arg = parse_night_action(replies.get(p, ""), alive, p)
            if act == "invalid":
                private_notes[p].append(arg)
                actions[p] = ("guard", None)
            else:
                actions[p] = (act, arg)
            log(f"  [Day {day} 夜晚·{p}] {actions[p][0]}" + (f" -> {actions[p][1]}" if actions[p][1] else ""))

        blackout = st["blackout"]
        if blackout:
            public_events.append("【暗夜停电】午夜刚过，避难所突然全面断电，走廊陷入伸手不见五指的漆黑，所有警戒形同虚设！")
            master_details.append("停电生效（全员警戒失效）")

        # 1. 结算仓库领粮
        airdrop = st["airdrop"]
        seekers = [p for p in alive if actions[p][0] == "food"]
        if seekers:
            if airdrop == 0:
                public_events.append("仓库今天根本没有空投，去抢粮的人白跑一趟。")
                for p in seekers:
                    private_notes[p].append("你摸黑赶到仓库，结果空投箱空空如也。")
                master_details.append(f"{'、'.join(seekers)} 去空仓库扑空")
            elif len(seekers) <= airdrop:
                for p in seekers:
                    stats[p]["food"] += 1
                    private_notes[p].append("你顺利从仓库领到了 1 份口粮。")
                public_events.append(f"今晚有 {len(seekers)} 人前往仓库，和平分走了口粮。")
                master_details.append(f"{'、'.join(seekers)} 和平领粮")
            else:
                rng.shuffle(seekers)
                winners = seekers[:airdrop]
                losers = seekers[airdrop:]
                for p in winners:
                    stats[p]["food"] += 1
                    private_notes[p].append("仓库爆发抢粮混战，你死死护住了 1 份口粮！")
                for p in losers:
                    stats[p]["hp"] -= 1
                    private_notes[p].append("仓库爆发抢粮混战，你没抢到粮还挨了一顿闷棍（HP -1）！")
                public_events.append(
                    f"【仓库混战】抢粮爆发冲突！{'、'.join(winners)} 抢到了口粮，{'、'.join(losers)} 空手而归且挂了彩（HP -1）！"
                )
                master_details.append(f"抢粮混战：{'、'.join(winners)}胜，{'、'.join(losers)}伤")

        # 2. 结算偷窃（随机打乱出手顺序，消除座次偏差）
        thieves = [p for p in alive if actions[p][0] == "steal"]
        rng.shuffle(thieves)
        for p in thieves:
            target = actions[p][1]
            if target not in alive:
                continue
            if actions[target][0] == "guard" and not blackout:
                public_events.append(f"【当场抓包】{p} 昨晚潜入 {target} 房间偷粮，被警戒中的 {target} 抓了个正着！")
                private_notes[p].append(f"你去偷 {target} 的粮，结果对方早有防备，你当场暴露！")
                private_notes[target].append(f"你当场抓住了企图来偷粮的 {p}！")
                master_details.append(f"{p}偷{target}被抓包")
            elif stats[target]["food"] > 0:
                stats[target]["food"] -= 1
                stats[p]["food"] += 1
                private_notes[p].append(f"你趁夜从 {target} 房里顺走了 1 份口粮！")
                private_notes[target].append("天亮时你发现口粮少了 1 份，昨晚肯定遭贼了！")
                master_details.append(f"{p}偷走{target}1份粮")
            else:
                private_notes[p].append(f"你摸进 {target} 房间翻了一圈，对方穷得连 1 份口粮都没有。")
                master_details.append(f"{p}偷{target}扑空")

        # 3. 结算袭击
        attackers = [p for p in alive if actions[p][0] == "attack"]
        rng.shuffle(attackers)
        for p in attackers:
            target = actions[p][1]
            if target not in alive:
                continue
            if actions[target][0] == "guard" and not blackout:
                public_events.append(f"【当场抓包】{p} 昨晚企图偷袭 {target}，被警觉的 {target} 反手逼退，凶手当场暴露！")
                private_notes[p].append(f"你偷袭 {target} 失败，反被对方认出了真面目！")
                private_notes[target].append(f"你成功防住了 {p} 的致命偷袭！")
                master_details.append(f"{p}袭击{target}被防住")
            else:
                used_knife = stats[p]["weapon"] == "匕首"
                dmg = 2 if used_knife else 1
                if used_knife:
                    stats[p]["weapon"] = None
                stats[target]["hp"] -= dmg
                if used_knife:
                    public_events.append(f"【血案】{target} 昨晚遭到利刃重创，血流如注（HP -{dmg}），黑暗中没看清凶手！")
                    private_notes[p].append(f"你用匕首狠狠捅了 {target} 一刀（HP -{dmg}），匕首已损毁丢弃。")
                    private_notes[target].append(f"你在黑暗中被利刃重伤（HP -{dmg}），没看清是谁下的狠手！")
                    master_details.append(f"{p}持匕首重创{target}(-2HP)")
                else:
                    public_events.append(f"【暗袭】{target} 昨晚在黑暗中遭到偷袭受伤（HP -1），没看清袭击者！")
                    private_notes[p].append(f"你趁夜偷袭了 {target}（HP -1），趁乱溜回房间。")
                    private_notes[target].append("你在黑暗中被人偷袭打伤（HP -1），没看清是谁！")
                    master_details.append(f"{p}偷袭{target}(-1HP)")

        # 4. 每日基础口粮消耗与死亡结算
        dead_tonight = []
        for p in list(alive):
            if stats[p]["food"] > 0:
                stats[p]["food"] -= 1
            else:
                stats[p]["hp"] -= 1
                private_notes[p].append("今晚没有口粮充饥，你饿得头昏眼花（HP -1）。")
                master_details.append(f"{p}断粮挨饿(-1HP)")
            if stats[p]["hp"] <= 0:
                stats[p]["hp"] = 0
                dead_tonight.append(p)

        for p in dead_tonight:
            alive.remove(p)
            public_events.append(f"【噩耗】天亮时，大家发现 {p} 已经倒在冰冷的地板上，永远停止了呼吸。")

        if not public_events:
            public_events.append("昨晚风雪呼啸，表面上风平浪静，无人暴露行踪。")

        summary_pub = "\n".join(f"• {e}" for e in public_events)
        master_summary = "；".join(master_details) if master_details else "无人冲突"
        st["last_summary"] = master_summary

        events.append({
            "kind": "settlement",
            "label": f"DAY {day} · 夜晚结算",
            "text": summary_pub,
            "deaths": dead_tonight,
            "visible_to": ["all"],
        })

        for p in alive:
            notes_text = "\n".join(private_notes[p]) if private_notes[p] else "你安稳度过了这一夜。"
            st["inbox"][p].append(f"=== 第 {day} 夜结算 ===\n{summary_pub}\n【你的个人遭遇】\n{notes_text}")

        if len(alive) == 0:
            end_msg = "避难所全员覆灭！极寒与猜忌吞噬了每一个人，幕后黑手大获全胜！"
            events.append({"kind": "ending", "label": "GAME OVER · 全员覆灭", "text": end_msg, "visible_to": ["all"]})
            st["phase"] = "done"
            stop = True
        elif len(alive) == 1:
            winner = alive[0]
            end_msg = f"避难所只剩下 {winner} 一人独活！幸存者踩着同伴的尸体撑到了最后。"
            events.append({"kind": "ending", "label": f"GAME OVER · {winner} 独活", "text": end_msg, "visible_to": ["all"]})
            st["phase"] = "done"
            stop = True
        elif day >= MAX_DAYS:
            end_msg = f"第 {MAX_DAYS} 天暴风雪终于停息！救援队撬开了防爆门，最终存活者：{'、'.join(alive)}。"
            events.append({"kind": "ending", "label": "GAME OVER · 暴风雪停息", "text": end_msg, "visible_to": ["all"]})
            st["phase"] = "done"
            stop = True
        else:
            st["day"] = day + 1
            st["airdrop"] = 2
            st["blackout"] = False
            st["phase"] = "master"
            ledger = format_master_ledger(st["day"], alive, stats, master_summary)
            events.append({
                "kind": "ledger",
                "label": f"DAY {st['day']}/{MAX_DAYS} · 黑手账本",
                "text": ledger,
                "status": build_status_rows(alive, stats),
                "visible_to": [MASTER],
            })
            wake[MASTER] = ledger
    else:
        stop = True

    out = {"events": events, "state": st, "stop": stop}
    if wake:
        out["wake"] = wake
    return out


def main():
    seed = int(os.environ.get("MYPI_SEED", "42"))
    st = None
    for line in sys.stdin:
        line = line.strip()
        if not line:
            continue
        req = json.loads(line)
        if req.get("state") is not None:
            st = req["state"]
        elif st is None:
            st = init_state()
        out = step_state(st, req.get("tick", 0), req.get("replies", {}), seed)
        sys.stdout.write(json.dumps(out, ensure_ascii=False) + "\n")
        sys.stdout.flush()


if __name__ == "__main__":
    main()
