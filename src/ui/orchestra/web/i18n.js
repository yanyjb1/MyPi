(() => {
  const STORAGE_KEY = "mypi.orch.lang";

  const DICT = {
    zh: {
      branches: "BRANCHES · 分支",
      cast: "CAST · 角色名册",
      view_player: "玩家视角",
      view_god: "上帝视角",
      theme_title: "切换暗黑/漫画白主题",
      lang_btn: "EN",
      lang_title: "切换为英文界面",
      logs_btn: "日志",
      logs_title: "显示或隐藏 Baton 动作与调试日志",
      probes_btn: "探针",
      probes_title: "探针记录",
      probes_head: "PROBES · 探针大实话",
      close: "关闭",
      connecting: "连接中…",
      loading_latest: "正在加载最新记录…",
      loading_older: "正在加载更早记录…",
      load_older: "还有 {n} 条更早记录 · 向上滑动或点击加载",
      loading_older_probes: "正在加载更早探针…",
      load_older_probes: "还有 {n} 条更早探针 · 向下滑动或点击加载",
      probes_hidden: "当前为玩家视角，已屏蔽探针大实话以防剧透。\n点击顶部「上帝视角」即可偷看全员内心戏。",
      probes_click_load: "点击加载最新探针…",
      probes_empty: "暂无探针记录",
      mention_title: "点击插入 @{name} 私信",
      composer_placeholder: "随时可打草稿，点击左侧角色可快捷 @私信；轮到你时按 Enter 发送（Shift+Enter 换行）",
      composer_wait_start: "等待开局…",
      composer_your_turn: "YOUR TURN · 轮到 {role} 出手（Enter 发送）",
      composer_done: "SHOW'S OVER · 实验已结束",
      composer_paused: "PAUSED · 实验已暂停",
      composer_waiting_roles: "等待 {roles} 行动中…",
      composer_waiting_next: "等待下一回合…",
      status_done: "SHOW'S OVER · 实验已结束",
      status_paused: "PAUSED · {reason}",
      status_your_turn: "YOUR TURN · 轮到 {role} 出手",
      status_thinking: "正在等待 {roles} 思考…",
      status_running: "运行中",
      role_sep: "、",
      broadcast_head: "全体公告 · R{round}",
      direct_tag: "定向消息",
      done_reason: "结束原因：{reason}",
      done_default: "实验已结束",
      pause_default: "实验已暂停",
      input_prompt: "[输入提示 → {role}]\n{prompt}",
      badge_your_cmd: "你的指令",
      badge_thoughts: "心里话",
      badge_speech: "发言",
      badge_public: "公屏",
      tag_radio: "匿名无线电",
      tag_whisper: "暗中私聊",
      tag_broadcast: "紧急广播",
      tag_settlement: "夜晚结算",
      tag_ledger: "黑手账本",
      tag_receipt: "回执",
      tag_log: "日志",
      tag_record: "记录",
      fail_line: "[FAIL · R{round} · {who} · 第 {attempt} 次] 已回滚 #{failed} → #{next}\n{error}",
      retry_error: "[重试报错 · R{round} · {role}] {error}",
      log_action: "动作 · R{round}",
      log_relation: "关系 · R{round}",
      log_unmatched: "未匹配 · R{round}",
      log_unmatched_sum: "{n} 条未命中语法",
      log_missing: "缺必填 · R{round}",
      log_missing_sum: "{n} 项缺失",
      log_missing_prefix: "缺少 ",
      log_wake_skipped: "跳过唤醒 · R{round}",
      log_say_skipped: "跳过发言 · R{round}",
      food_count: "粮 ×{n}",
    },
    en: {
      branches: "BRANCHES",
      cast: "CAST",
      view_player: "Player",
      view_god: "God View",
      theme_title: "Toggle dark / light theme",
      lang_btn: "中",
      lang_title: "Switch to Chinese UI",
      logs_btn: "Logs",
      logs_title: "Show or hide Baton action & debug logs",
      probes_btn: "Probes",
      probes_title: "Probe records",
      probes_head: "PROBES",
      close: "Close",
      connecting: "Connecting…",
      loading_latest: "Loading latest records…",
      loading_older: "Loading older records…",
      load_older: "{n} older records · Scroll up or click to load",
      loading_older_probes: "Loading older probes…",
      load_older_probes: "{n} older probes · Scroll down or click to load",
      probes_hidden: "Hidden in Player view to prevent spoilers.\nSwitch to God View to inspect probes.",
      probes_click_load: "Click to load latest probes…",
      probes_empty: "No probe records yet",
      mention_title: "Click to insert @{name}",
      composer_placeholder: "Draft anytime; click a role on the left to @mention; press Enter to send (Shift+Enter for newline)",
      composer_wait_start: "Waiting to start…",
      composer_your_turn: "YOUR TURN · {role} to act (Enter to send)",
      composer_done: "SHOW'S OVER · Run finished",
      composer_paused: "PAUSED · Run paused",
      composer_waiting_roles: "Waiting for {roles}…",
      composer_waiting_next: "Waiting for next round…",
      status_done: "SHOW'S OVER · Run finished",
      status_paused: "PAUSED · {reason}",
      status_your_turn: "YOUR TURN · {role} to act",
      status_thinking: "Waiting for {roles}…",
      status_running: "Running",
      role_sep: ", ",
      broadcast_head: "BROADCAST · R{round}",
      direct_tag: "DIRECT",
      done_reason: "Reason: {reason}",
      done_default: "Run finished",
      pause_default: "Run paused",
      input_prompt: "[Input prompt → {role}]\n{prompt}",
      badge_your_cmd: "Your turn",
      badge_thoughts: "Thoughts",
      badge_speech: "Reply",
      badge_public: "Public",
      tag_radio: "Radio",
      tag_whisper: "Whisper",
      tag_broadcast: "Broadcast",
      tag_settlement: "Settlement",
      tag_ledger: "Ledger",
      tag_receipt: "Receipt",
      tag_log: "Log",
      tag_record: "Record",
      fail_line: "[FAIL · R{round} · {who} · attempt {attempt}] Rolled back #{failed} → #{next}\n{error}",
      retry_error: "[RETRY ERROR · R{round} · {role}] {error}",
      log_action: "ACTION · R{round}",
      log_relation: "RELATION · R{round}",
      log_unmatched: "UNMATCHED · R{round}",
      log_unmatched_sum: "{n} unmatched",
      log_missing: "MISSING · R{round}",
      log_missing_sum: "{n} missing",
      log_missing_prefix: "missing ",
      log_wake_skipped: "WAKE SKIPPED · R{round}",
      log_say_skipped: "SAY SKIPPED · R{round}",
      food_count: "Food ×{n}",
    },
  };

  let current = "en";

  function normalize(code) {
    return code === "zh" ? "zh" : "en";
  }

  function init(defaultLang) {
    let saved = null;
    try {
      saved = localStorage.getItem(STORAGE_KEY);
    } catch {
      // Ignore storage errors in restricted contexts.
    }
    current = normalize(saved || defaultLang || "en");
    applyStatic();
  }

  function set(lang) {
    current = normalize(lang);
    try {
      localStorage.setItem(STORAGE_KEY, current);
    } catch {
      // Ignore storage errors.
    }
    applyStatic();
  }

  function toggle() {
    set(current === "zh" ? "en" : "zh");
    return current;
  }

  function t(key, vars) {
    const table = DICT[current] || DICT.en;
    let out = table[key] ?? DICT.en[key] ?? key;
    if (vars) {
      for (const [k, v] of Object.entries(vars)) {
        out = out.replaceAll(`{${k}}`, String(v ?? ""));
      }
    }
    return out;
  }

  function applyStatic() {
    document.documentElement.lang = current === "zh" ? "zh-CN" : "en";
    for (const el of document.querySelectorAll("[data-i18n]")) {
      el.textContent = t(el.dataset.i18n);
    }
    for (const el of document.querySelectorAll("[data-i18n-title]")) {
      el.title = t(el.dataset.i18nTitle);
    }
    for (const el of document.querySelectorAll("[data-i18n-placeholder]")) {
      el.placeholder = t(el.dataset.i18nPlaceholder);
    }
  }

  window.OrchI18n = { init, get: () => current, set, toggle, t, applyStatic };
})();
