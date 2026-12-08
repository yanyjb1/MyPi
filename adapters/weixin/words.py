# Everything the bot says, in two languages, picked once from `config.ui.lang` at startup.

# The language this bot speaks now; `zh` speaks Chinese and anything else English.
LANG = "en"

# One entry per thing the bot can say: English first, Chinese second.
WORDS = {
    "text_only": ("Only words, pictures and files reach a session; that message carried none.", "喵呜，人家只收文字、图片和文件啦，这条消息里什么都没有喵~"),
    "no_current": ("Nothing is selected here. /list to pick a session, or /new to start one.", "现在还没有选中任何会话喵~ 用 /list 挑一个，或者用 /new 新建一个吧！"),
    "queued": ("Session %(session)d is running; this line is waiting in its mailbox.", "%(session)d 号会话还在忙着跑呢，这句话先放进信箱排队喵~"),
    "reply_prefix": ("You last replied at %(at)s\n", "你上次回复于：%(at)s\n"),
    "message_suffix": ("\nThis message was sent at %(at)s (from weixin)", "\n本条消息发送于：%(at)s（来自 weixin）"),
    "spawn_failed": ("Cannot start one: %(words)s", "呜喵，新会话建不起来了：%(words)s"),
    "profile_fallback": ("Unknown profile \"%(profile)s\"; falling back to the default profile.", "呜喵，找不到「%(profile)s」这个配置（是不是名字写错啦？），先帮你回落到默认配置启动喵~"),
    "spawn_no_id": ("Cannot start one: the door gave no number.", "呜喵，桥那边没有给新会话编号呢…"),
    "spawned": ("Session %(session)d is up.", "%(session)d 号会话已经乖乖建好起来了喵~"),
    "spawn_cwd": ("\nIts directory is %(cwd)s", "\n工作目录在 %(cwd)s 喵"),
    "no_token": ("No bot token: put it in weixin-bridge.json under this config root, or set WEIXIN_BOT_TOKEN.", "找不到 bot token 喵！请填进配置根下的 weixin-bridge.json，或者设置 WEIXIN_BOT_TOKEN 环境变量~"),
    "round_ended": ("Session #%(session)d finished; it said: %(words)s", "%(session)d 号会话跑完啦喵！最后说的是：%(words)s"),
    "no_words": ("(no words)", "（没有正文）"),
    "no_pairing": ("No contact is paired yet.", "还没有绑定任何联系人喵~"),
    "paired": ("Paired. /help for the commands.", "绑定成功啦！发送 /help 可以查看所有指令喵~"),
    "handle_failed": ("That did not go through: %(words)s", "呜呜，这句话没处理成功喵：%(words)s"),
    "attach_photo": ("[weixin] the user sent a picture (%(size)s, %(bytes)s): %(path)s", "[weixin] 用户发来一张图片（%(size)s，%(bytes)s）：%(path)s"),
    "attach_file": ("[weixin] the user sent a file %(name)s (%(bytes)s): %(path)s", "[weixin] 用户发来一个文件 %(name)s（%(bytes)s）：%(path)s"),
    "attach_send": ("To send a file back, run: %(script)s --file <path> --text <one line>", "要发文件回去，运行：%(script)s --file <路径> --text <一句话>"),
    "attach_failed": ("Cannot take that attachment: %(words)s", "呜喵，这个附件没收下来：%(words)s"),
    "attach_untaken": ("This bot takes words, pictures and documents only; a %(kind)s is not one.", "人家只收文字、图片和文件啦，%(kind)s 这种东西接不住喵~"),
    "file_sent": ("Sent to you: %(name)s", "文件 %(name)s 已经叼过去发给主人啦喵~"),
    "file_missing": ("No such file: %(path)s", "找不到这个文件喵：%(path)s"),
    "file_too_big": ("Weixin takes no file above %(size)s.", "微信不收超过 %(size)s 的文件喵~"),
    "file_failed": ("Cannot send that file: %(words)s", "呜呜，这个文件没发出去喵：%(words)s"),
    "say_need_words": ("--say needs the words to send.", "--say 后面要写上想发的话喵~"),
    "stream_lost": ("session %(session)d: the stream ended, reopening", "会话 %(session)d 的连接断了，正在努力重新接上喵~"),
    "awake": ("I am up. /help for the commands.", "早安/晚安~ 人家醒过来啦！发送 /help 看指令喵~"),
    "restarting": ("Restarting; I will say so when I am up.", "正在重启喵，等我醒过来再叫主人~"),
    "unreachable": ("The door did not answer: %(words)s", "呜喵，桥那边没有应答：%(words)s"),
    "unreadable": ("The door answered something unreadable.", "呜喵，桥那边回了看不懂的东西…"),
    "running": ("running: ", "正在跑："),
    "failed_note": (" (%(count)d failed)", "（%(count)d 个失败了喵）"),
    "unknown_command": ("No such command /%(word)s. /help lists the ones there are.", "没有 /%(word)s 这个指令喵~ 发 /help 看看能用哪些吧！"),
    "help": (
        "Whatever you send goes to the session being talked to. Commands: /list sessions, /attach <id> switch to that session, /new [dir] start a draft, /draft show the draft, /host hand the current session to the background, /quit [id] let the current or named session go, /delete [id] delete the current or named session, /switch [model] pick a model (/model is the same), /effort [rung] pick a rung, /profile [name] drafts only, /cdp [path] pick a directory (/cd is the same), /name <name> name the session, /usage the bill, /compact [focus] compact the context, /esc interrupt the round running (/stop is the same), /restart bring this bot back as a fresh process.",
        "直接发消息过来，就会发给当前选中的会话喵~\n常用指令：\n/list 看会话列表\n/attach 编号 切到那个会话\n/new [目录] 新建会话草稿\n/draft 看当前草稿\n/host 把当前会话放到后台托管\n/quit [编号] 退出当前或指定会话\n/delete [编号] 删除当前或指定会话\n/switch [模型] 换模型（/model 也行）\n/effort [档位] 调思考深度\n/profile [配置] 选配置（仅草稿有效）\n/cdp [路径] 换目录（/cd 也行）\n/name 名字 给会话改名\n/usage 看花费账单\n/compact [重点] 压缩上下文\n/esc 打断正在跑的回合（/stop 也行）\n/restart 重启机器人",
    ),
    "no_sessions": ("No sessions yet. /new starts one.", "现在还没有会话喵~ 发 /new 新建一个吧！"),
    "empty_session": ("(empty)", "（空会话）"),
    "more_sessions": ("…%(count)d more", "…还有 %(count)d 个喵"),
    "ls_legend": ("▶ talking　● hosted　· neither", "▶ 当前对话　● 后台托管中　· 闲置"),
    "draft_new": (
        "Draft started: directory %(cwd)s, model %(model)s, effort %(effort)s, profile %(profile)s. Say the first thing when it looks right, and the session comes into being.",
        "新草稿准备好啦喵！目录：%(cwd)s，模型：%(model)s，思考深度：%(effort)s，配置：%(profile)s。调好后直接发第一句话，就会正式开跑喵~",
    ),
    "default_value": ("(default)", "（默认）"),
    "no_draft": ("There is no draft. /new starts one.", "现在没有草稿喵~ 发 /new 新建一个吧！"),
    "draft_show": ("Draft:\ndirectory %(cwd)s\nmodel %(model)s\neffort %(effort)s\nprofile %(profile)s", "当前草稿喵：\n目录：%(cwd)s\n模型：%(model)s\n思考深度：%(effort)s\n配置：%(profile)s"),
    "attach_need_id": ("/attach takes a number; /list shows them.", "/attach 后面要带上会话编号喵，编号可以在 /list 里看~"),
    "attach_full": ("No room to keep session %(session)d, so nothing would hold it alive; /quit <id> one first.", "呜喵，后台托管的名额已经满啦，%(session)d 号放不过去！请先 /quit 编号 退出一个后台会话再切喵~"),
    "attached": ("Talking to %(session)d.\n%(name)s · %(address)s · %(cwd)s", "已经切到 %(session)d 号会话啦喵~\n%(name)s · %(address)s · %(cwd)s"),
    "auto_hosted": ("Handed session %(session)d to the background.", "已顺手把 %(session)d 号放到后台托管啦喵~"),
    "auto_host_failed": ("Could not hand session %(session)d to the background (%(reason)s); switching anyway.", "旧会话 %(session)d 号托管没成功（%(reason)s），直接切走啦喵~"),
    "session_gone": ("Session %(session)d is gone.", "%(session)d 号会话已经不在了喵~"),
    "unnamed": ("(unnamed)", "（未命名）"),
    "host_no_current": ("Nothing is selected here. /list to pick a session, or /new to start one.", "现在还没有选中会话喵~ 用 /list 挑一个，或 /new 新建一个吧！"),
    "host_full": ("The bot holds no room; /quit <id> one first.", "后台托管的名额满啦喵，先 /quit 编号 放掉一个再来吧~"),
    "hosted": ("Session %(session)d is on the background; I will say when its round ends. /attach another session, or /new to start one.", "%(session)d 号已经放到后台托管啦喵，跑完这轮我来通知主人~ 可以用 /attach 切去别的会话，或 /new 开新的！"),
    "quit_no_session": ("/quit needs a session: /attach one first, or pass an id.", "/quit 需要指定一个会话喵：先 /attach 一个，或者带上编号~"),
    "quit_running": ("Session %(session)d is still running. /esc it before letting go.", "%(session)d 号还在跑呢喵！先用 /esc 打断它再退出吧~"),
    "quit_gone": ("Session %(session)d was already gone; dropped it.", "%(session)d 号会话本来就不在了，已经帮你清掉记录喵~"),
    "quit_done": ("Session %(session)d is let go, and the door with it.", "%(session)d 号已经乖乖退出，桥那边也放手啦喵~"),
    "delete_no_session": ("/delete needs a session: /attach one first, or pass an id.", "/delete 需要指定一个会话喵：先 /attach 一个，或者带上编号~"),
    "deleted": ("Session %(session)d is deleted.", "%(session)d 号会话已经彻底删掉啦喵~"),
    "no_target": ("Nothing is selected and there is no draft. /list or /new.", "现在既没有选中会话，也没有草稿喵~ 用 /list 或 /new 吧！"),
    "no_models": ("No model is available.", "现在没有可用的模型喵…"),
    "pick_models": ("Models; send /switch with the number:", "可选模型列表喵，发 /switch 编号 就能切换："),
    "no_pick_switch": ("No such number. /switch lists them.", "没有这个编号喵~ 发 /switch 看看列表吧！"),
    "bad_address": ("It has to read provider:model. /switch lists them.", "格式要写成 provider:model 才行喵~ 发 /switch 看列表！"),
    "draft_model": ("The draft is on %(model)s now.", "草稿的模型已经换成 %(model)s 啦喵~"),
    "session_model": ("Session %(session)d is on %(model)s now.", "%(session)d 号会话的模型换成 %(model)s 啦喵~"),
    "no_rungs": ("This model takes no thinking effort.", "这个模型不支持调思考深度喵~"),
    "pick_rungs": ("Rungs; send /effort with the name:", "可选档位喵，发 /effort 档位名 就能切换："),
    "rungs_only": ("This model takes only these: %(rungs)s", "这个模型只支持这些档位喵：%(rungs)s"),
    "draft_effort": ("The draft's effort is %(effort)s now.", "草稿的思考深度换成 %(effort)s 啦喵~"),
    "session_effort": ("Session %(session)d runs on %(effort)s now.", "%(session)d 号会话的思考深度换成 %(effort)s 啦喵~"),
    "pick_dirs": ("Directories under %(dir)s; send /cdp with the number:", "%(dir)s 下面的目录喵，发 /cdp 编号 就能切换："),
    "no_dirs": ("(no subdirectory)", "（没有子目录喵）"),
    "up_one": ("One level up: /cdp ..", "回上一级：/cdp .."),
    "or_path": ("Or give a path: /cdp /some/where", "或者直接发路径：/cdp /某个/地方"),
    "no_pick_cwd": ("No such number. /cdp lists them.", "没有这个编号喵~ 发 /cdp 看列表！"),
    "draft_cwd": ("The draft's directory is %(cwd)s now.", "草稿的目录换成 %(cwd)s 啦喵~"),
    "session_cwd": ("Session %(session)d stands in %(cwd)s now.", "%(session)d 号会话的目录换成 %(cwd)s 啦喵~"),
    "name_need": ("/name takes a name.", "/name 后面要写上想改的名字喵~"),
    "draft_no_name": ("A draft has no name yet; it gets one when it is born.", "草稿还没有名字呢，等它正式建出来再改吧喵~"),
    "renamed": ("Session %(session)d is called「%(name)s」now.", "%(session)d 号会话改名叫「%(name)s」啦喵~"),
    "profile_fixed": ("The profile is fixed when a session is born. /new a draft to pick one.", "配置只能在新建会话时选定，建好后就改不了啦喵~ 发 /new 开个草稿再挑吧！"),
    "no_profiles": ("No profile under this directory.", "这个目录下没有可用的配置喵~"),
    "pick_profiles": ("Profiles; send /profile with the number:", "可选配置列表喵，发 /profile 编号 就能选："),
    "no_pick_profile": ("No such number. /profile lists them.", "没有这个编号喵~ 发 /profile 看列表！"),
    "draft_profile": ("The draft's profile is %(profile)s now.", "草稿的配置换成 %(profile)s 啦喵~"),
    "no_bill": ("No session, no bill.", "还没有选中会话，看不到账单喵~"),
    "bill_head": ("Session %(session)d · %(address)s", "%(session)d 号会话 · %(address)s"),
    "bill_tokens": ("tokens  %(total)s (in %(prompt)s / out %(completion)s)", "token  %(total)s（输入 %(prompt)s / 输出 %(completion)s）"),
    "bill_cache": ("cache  %(percent)d%% hit", "缓存  命中 %(percent)d%%"),
    "bill_no_tokens": ("tokens  none yet", "token  还没有消耗喵"),
    "bill_cost": ("cost  ¥%(cny).3f / $%(usd).3f", "花费  ¥%(cny).3f / $%(usd).3f"),
    "bill_context_window": ("context  %(mark)s%(context)s / %(window)s (%(percent)d%%)", "上下文  %(mark)s%(context)s / %(window)s（%(percent)d%%）"),
    "bill_context": ("context  %(mark)s%(context)s", "上下文  %(mark)s%(context)s"),
    "bill_rounds": ("rounds  %(rounds)d", "轮次  %(rounds)d"),
    "no_compact": ("No session, nothing to compact.", "还没有选中会话，没什么可压缩的喵~"),
    "compacting": ("Session %(session)d started compacting.", "%(session)d 号会话开始压缩上下文啦喵~"),
    "no_stop": ("Nothing is running here.", "现在没有选中会话在跑喵~"),
    "stopped": ("Session %(session)d is interrupted.", "已经帮主人把 %(session)d 号会话打断啦喵~"),
    "login_intro": ("No bot token found: scan the code below with Weixin to bind this bot.", "没有找到 bot token 喵~ 用手机微信扫下面的二维码，把这个机器人绑好吧！"),
    "login_scan": ("Scan this with Weixin:", "请用微信扫这个二维码喵："),
    "login_pin": ("Enter the number shown on your phone: ", "请输入手机微信上显示的数字喵："),
    "login_scanned": ("Scanned; confirm on your phone.", "扫到啦，请在手机上确认喵~"),
    "login_refresh": ("The code expired or too many tries; showing a fresh one.", "二维码过期或输错太多次啦，换一张新的喵~"),
    "login_expired": ("The code kept failing; start the login again.", "二维码一直失效，请重新发起登录喵~"),
    "login_already": ("This bot is already bound; nothing to do.", "这个机器人已经绑过了喵，不用重复绑~"),
    "login_timeout": ("Login timed out; try again.", "登录超时啦，请重试喵~"),
    "login_failed": ("Login failed: %(reason)s", "登录失败喵：%(reason)s"),
    "login_linked": ("Bound. The token is saved; this bot is ready.", "绑定成功啦喵！token 已经存好，可以直接跑了~"),
}

# The server's own refusal keys this bot can itself cause; any other key is shown as it arrived.
REFUSALS = {
    "busy": ("That session is already in a turn.", "那个会话正在忙着跑这一轮呢喵~"),
    "child_message": ("A child session takes no messages.", "子会话不直接收消息喵~"),
    "no_session": ("No such session.", "找不到这个会话喵，是不是已经被删掉了？"),
    "writer_required": ("Another front end is writing to that session.", "别的前端正在写这个会话呢喵~"),
    "effort_unsupported": ("This model takes no thinking effort.", "这个模型不支持调思考深度喵~"),
    "effort_not_declared": ("This model does not declare that rung.", "这个模型没有这一档思考深度喵~"),
    "config_key_unknown": ("No such configuration key.", "没有这个配置项喵~"),
    "no_default_model": ("No default model is configured.", "还没有配置默认模型喵~"),
}


# Speak the language the configuration named: `zh` reads the Chinese column, anything else English.
def choose(lang):
    global LANG
    LANG = "zh" if str(lang or "").strip().lower() == "zh" else "en"


# One entry, filled: `%(name)s` in the table takes the same keyword here.
def t(key, **args):
    pair = WORDS[key]
    line = pair[1] if LANG == "zh" else pair[0]
    return line % args if args else line


# One known refusal in the current language, or None when this bot does not know that key.
def refusal(key):
    pair = REFUSALS.get(key)
    if pair is None:
        return None
    return pair[1] if LANG == "zh" else pair[0]
