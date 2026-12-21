(() => {
  const PALETTE = ["#e60012", "#00b4d8", "#ffd100", "#2ec4b6", "#ff6b35", "#9b5de5", "#f15bb5", "#8ac926"];

  const state = {
    meta: null,
    branch: "b0",
    humanRole: null,
    view: "god",
    hasLogEvents: false,
    round: 0,
    paused: null,
    lastSeq: -1,
    waking: new Set(),
    pending: null,
    done: false,
    events: [],
    probes: [],
    colors: new Map(),
    es: null,
  };

  const $ = (id) => document.getElementById(id);
  const feedEl = $("feed");
  const inputEl = $("input");
  const sendBtn = $("send-btn");
  const composerEl = $("composer");

  function colorOf(name) {
    if (!state.colors.has(name)) {
      const idx = state.colors.size % PALETTE.length;
      state.colors.set(name, PALETTE[idx]);
    }
    return state.colors.get(name);
  }

  function escapeHtml(s) {
    return String(s).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
  }

  function setView(mode) {
    state.view = mode;
    $("view-player").classList.toggle("active", mode === "player");
    $("view-god").classList.toggle("active", mode === "god");
    renderSidebar();
    renderFeed();
    renderProbes();
  }

  function visibleInView(ev) {
    if (state.view === "god" || !state.humanRole) return true;
    const me = state.humanRole;
    if (ev.type === "say") return !ev.to || ev.to === "all" || ev.to === me;
    if (ev.type === "reply") return ev.from === me;
    if (ev.type === "log") {
      const data = ev.data;
      if (data && typeof data === "object" && Array.isArray(data.visible_to)) {
        return data.visible_to.includes("all") || data.visible_to.includes(me);
      }
      return true;
    }
    return ev.type !== "fail";
  }

  function insertMention(roleName) {
    if (!state.humanRole || roleName === state.humanRole || state.done) return;
    const prefix = `@${roleName} `;
    const val = inputEl.value;
    const sep = val && !val.endsWith("\n") ? "\n" : "";
    inputEl.value = val + sep + prefix;
    inputEl.focus();
  }

  function renderFeed() {
    const nearBottom = feedEl.scrollHeight - feedEl.scrollTop - feedEl.clientHeight < 120;
    feedEl.innerHTML = "";
    for (const ev of state.events) {
      if (ev.type === "round" || ev.type === "wake" || ev.type === "done" || !visibleInView(ev)) continue;
      const node = buildEventNode(ev);
      if (node) feedEl.appendChild(node);
    }
    if (nearBottom) feedEl.scrollTop = feedEl.scrollHeight;
  }

  function renderSidebar() {
    if (!state.meta) return;
    $("exp-name").textContent = state.meta.name;

    const multiBranch = state.meta.branches.length > 1;
    $("branch-section").hidden = !multiBranch;
    if (multiBranch) {
      const bList = $("branch-list");
      bList.innerHTML = "";
      for (const b of state.meta.branches) {
        const li = document.createElement("li");
        li.className = "nav-item" + (b === state.branch ? " active" : "");
        li.innerHTML =
          `<span class="dot" style="background:${colorOf(b)}"></span>` +
          `<span class="nav-name">${escapeHtml(b)}</span>`;
        li.addEventListener("click", () => switchBranch(b));
        bList.appendChild(li);
      }
    }

    const rList = $("role-list");
    rList.innerHTML = "";
    for (const r of state.meta.roles) {
      const li = document.createElement("li");
      li.className = "nav-item" + (r.human ? " is-human" : "");
      const thinking = state.waking.has(r.name) && !(state.pending && state.pending.role === r.name);
      let badge = "";
      if (r.human) badge = `<span class="tag me">YOU</span>`;
      else if (thinking) badge = `<span class="tag thinking">THINK</span>`;
      const subtitle = r.title && r.title !== r.name ? `<span class="nav-sub">${escapeHtml(r.title)}</span>` : "";
      li.innerHTML =
        `<span class="dot" style="background:${colorOf(r.name)}"></span>` +
        `<span class="nav-name">${escapeHtml(r.name)}${subtitle}</span>` +
        badge;
      if (state.humanRole && !r.human) {
        li.title = `点击插入 @${r.name} 私信`;
        li.addEventListener("click", () => insertMention(r.name));
      }
      rList.appendChild(li);
      if (state.view === "god" && r.vars && Object.keys(r.vars).length) {
        const cardEl = document.createElement("div");
        cardEl.className = "role-card-preview";
        cardEl.textContent = Object.entries(r.vars).map(([k, v]) => `${k}: ${v}`).join("\n");
        rList.appendChild(cardEl);
      }
    }
  }

  function extractInnerThoughts(text) {
    const structuredRe =
      /^(?:[@＠]|(?:改?行动|工位行动|晚间行动|汇报|日报|今日汇报|反思|日记|复盘|转正|淘汰|评语)\s*[:：]|(?:结束对话|不回复|无需回复)\s*$)/;
    const kept = [];
    for (const rawLine of String(text || "").split("\n")) {
      const cleaned = rawLine
        .replace(/\*\*|`/g, "")
        .trim()
        .replace(/^[-*•·]\s+/, "");
      if (!cleaned || structuredRe.test(cleaned)) continue;
      kept.push(rawLine.trim());
    }
    return kept.join("\n").trim();
  }

  function appendEvent(ev) {
    state.events.push(ev);
    if (ev.type === "log" && !state.hasLogEvents) {
      state.hasLogEvents = true;
      renderFeed();
      return;
    }
    if (ev.type === "round") {
      state.round = ev.round;
      state.paused = null;
      updateStatus();
      return;
    }
    if (ev.type === "wake") {
      state.waking = new Set(ev.who || []);
      state.paused = null;
      renderSidebar();
      updateComposer();
      updateStatus();
      return;
    }
    if (ev.type === "pause") {
      state.paused = ev.reason || "已暂停";
      state.waking.clear();
      renderSidebar();
      updateComposer();
      updateStatus();
    }
    if (ev.type === "done") {
      state.done = true;
      state.paused = null;
      state.waking.clear();
      renderSidebar();
      updateComposer();
      updateStatus();
      return;
    }
    if (ev.type === "reply") {
      state.waking.delete(ev.from);
      renderSidebar();
      updateStatus();
    }
    if (!visibleInView(ev)) return;
    const nearBottom = feedEl.scrollHeight - feedEl.scrollTop - feedEl.clientHeight < 120;
    const node = buildEventNode(ev);
    if (node) {
      feedEl.appendChild(node);
      if (nearBottom) feedEl.scrollTop = feedEl.scrollHeight;
    }
  }

  function buildSpeechRow(from, text, round, badgeText, extraClass) {
    const row = document.createElement("div");
    const isMe = state.humanRole && from === state.humanRole;
    row.className = "msg-row" + (isMe ? " me" : "") + (extraClass ? ` ${extraClass}` : "");

    const av = document.createElement("div");
    av.className = "avatar";
    av.style.background = colorOf(from);
    av.textContent = from.slice(0, 2);

    const body = document.createElement("div");
    body.className = "msg-body";

    const meta = document.createElement("div");
    meta.className = "msg-meta";
    const nameSpan = document.createElement("span");
    nameSpan.className = "speaker-ribbon";
    nameSpan.style.setProperty("--speaker-color", colorOf(from));
    nameSpan.textContent = from;
    meta.appendChild(nameSpan);

    if (badgeText) {
      const tag = document.createElement("span");
      tag.className = "msg-badge";
      tag.textContent = badgeText;
      meta.appendChild(tag);
    }

    const roundSpan = document.createElement("span");
    roundSpan.className = "msg-tick";
    roundSpan.textContent = `R${round}`;
    meta.appendChild(roundSpan);

    const bubble = document.createElement("div");
    bubble.className = "bubble";
    bubble.textContent = text;

    body.appendChild(meta);
    body.appendChild(bubble);
    row.appendChild(av);
    row.appendChild(body);
    return row;
  }

  function buildLogNode(ev) {
    const data = ev.data;
    if (!data || typeof data !== "object") {
      const div = document.createElement("div");
      div.className = "p5-card msg-narrate";
      div.textContent = `[日志 · R${ev.round}] ${JSON.stringify(data)}`;
      return div;
    }

    const kind = data.kind || "";
    if (kind === "public" && typeof data.from === "string" && typeof data.text === "string") {
      return buildSpeechRow(data.from, data.text, ev.round, "公屏", "is-public");
    }

    if ((kind === "whisper" || kind === "radio") && typeof data.text === "string") {
      const card = document.createElement("div");
      card.className = `p5-card msg-secret is-${kind}`;
      const tag = kind === "radio" ? "匿名无线电" : "暗中私聊";
      const route = `${escapeHtml(data.from || "?")} ▶ ${escapeHtml(data.to || "?")}`;
      card.innerHTML =
        `<div class="secret-head"><span class="skew-tag">${tag}</span><span class="secret-route">${route}</span></div>` +
        `<div class="secret-body">${escapeHtml(data.text)}</div>`;
      return card;
    }

    if (kind === "phase" || kind === "ending") {
      const card = document.createElement("div");
      card.className = kind === "ending" ? "p5-card msg-ending" : "p5-card msg-phase";
      const label = data.label || (kind === "ending" ? "GAME OVER" : `ROUND ${ev.round}`);
      card.innerHTML =
        `<div class="banner-head"><span class="banner-tag">${escapeHtml(label)}</span></div>` +
        `<div class="banner-body">${escapeHtml(data.text || "")}</div>`;
      return card;
    }

    if (kind === "broadcast") {
      const card = document.createElement("div");
      card.className = "p5-card msg-broadcast";
      card.innerHTML =
        `<div class="broadcast-head">${escapeHtml(data.label || "紧急广播")}</div>` +
        `<div class="broadcast-body">${escapeHtml(data.text || "")}</div>`;
      return card;
    }

    if (kind === "settlement") {
      const card = document.createElement("div");
      card.className = "p5-card msg-settlement";
      const deaths =
        Array.isArray(data.deaths) && data.deaths.length
          ? `<div class="death-strip">OUT: ${data.deaths.map(escapeHtml).join(" / ")}</div>`
          : "";
      card.innerHTML =
        `<div class="settle-head"><span>${escapeHtml(data.label || "夜晚结算")}</span>${deaths}</div>` +
        `<div class="settle-body">${escapeHtml(data.text || "")}</div>`;
      return card;
    }

    if (kind === "ledger") {
      const card = document.createElement("div");
      card.className = "p5-card msg-ledger";
      let gridHtml = "";
      if (Array.isArray(data.status) && data.status.length) {
        const items = data.status.map((s) => {
          const maxHp = s.max_hp || 3;
          let pips = "";
          for (let i = 0; i < maxHp; i++) {
            pips += `<span class="hp-pip${i < s.hp ? " on" : ""}"></span>`;
          }
          const wp = s.weapon ? `<span class="dossier-wp">${escapeHtml(s.weapon)}</span>` : "";
          const dead = s.alive ? "" : `<span class="dossier-dead">DEAD</span>`;
          return (
            `<div class="dossier-cell${s.alive ? "" : " is-dead"}">` +
            `<div class="dossier-top"><span class="dossier-name">${escapeHtml(s.name)}</span>${dead}${wp}</div>` +
            `<div class="dossier-stats"><span class="hp-pips">${pips}</span><span class="dossier-food">粮 ×${s.food}</span></div>` +
            `</div>`
          );
        });
        gridHtml = `<div class="ledger-grid">${items.join("")}</div>`;
      }
      const guideLines = String(data.text || "")
        .split("\n")
        .filter((l) => !l.trim().startsWith("- "));
      card.innerHTML =
        `<div class="ledger-head">${escapeHtml(data.label || "黑手账本")}</div>` +
        gridHtml +
        `<div class="ledger-note">${escapeHtml(guideLines.join("\n"))}</div>`;
      return card;
    }

    if (kind === "receipt") {
      const div = document.createElement("div");
      div.className = "p5-card msg-receipt";
      div.innerHTML =
        `<span class="skew-tag">${escapeHtml(data.label || "回执")}</span>` +
        `<span>${escapeHtml(data.text || "")}</span>`;
      return div;
    }

    const div = document.createElement("div");
    div.className = "p5-card msg-narrate";
    if (typeof data.text === "string") {
      const label = data.label || kind || "日志";
      div.textContent = `[${label}] ${data.text}`;
    } else {
      div.textContent = `[日志 · R${ev.round}] ${JSON.stringify(data)}`;
    }
    return div;
  }

  function buildEventNode(ev) {
    if (ev.type === "say") {
      const div = document.createElement("div");
      div.className = "p5-card msg-narrate";
      const prefix = ev.to && ev.to !== "all" ? `[旁白 → ${ev.to}]\n` : "[旁白]\n";
      div.textContent = prefix + ev.text;
      return div;
    }

    if (ev.type === "fail") {
      const div = document.createElement("div");
      div.className = "p5-card msg-fail";
      div.textContent =
        `[FAIL · R${ev.round} · ${ev.who} · 第 ${ev.attempt} 次] ` +
        `已回滚 #${ev.failed_session} → #${ev.next_session}\n${ev.error}`;
      return div;
    }

    if (ev.type === "pause") {
      const div = document.createElement("div");
      div.className = "p5-card msg-fail";
      div.textContent = `[PAUSE · R${ev.round}] ${ev.reason || "实验已暂停"}`;
      return div;
    }

    if (ev.type === "log") {
      return buildLogNode(ev);
    }

    if (ev.type === "reply") {
      const isMe = state.humanRole && ev.from === state.humanRole;
      if (isMe) {
        return buildSpeechRow(ev.from, ev.text, ev.round, "你的指令", "");
      }
      if (state.hasLogEvents) {
        const thoughts = extractInnerThoughts(ev.text);
        if (!thoughts) return null;
        return buildSpeechRow(ev.from, thoughts, ev.round, "心里话", "is-raw");
      }
      return buildSpeechRow(ev.from, ev.text, ev.round, "发言", "");
    }

    return null;
  }

  function renderProbes() {
    $("probe-count").textContent = String(state.probes.length);
    const body = $("probes-body");
    body.innerHTML = "";
    if (state.view === "player" && state.humanRole) {
      body.innerHTML = `<div class="empty-note">当前为玩家视角，已屏蔽探针大实话以防剧透。<br/>点击顶部「上帝视角」即可偷看全员内心戏。</div>`;
      return;
    }
    if (!state.probes.length) {
      body.innerHTML = `<div class="empty-note">暂无探针记录</div>`;
      return;
    }
    for (let i = state.probes.length - 1; i >= 0; i--) {
      const p = state.probes[i];
      const card = document.createElement("div");
      card.className = "probe-card";
      const whenTag = p.when ? ` · ${escapeHtml(p.when)}` : "";
      card.innerHTML =
        `<div class="probe-head"><span class="probe-who">${escapeHtml(p.who)}</span><span>R${p.round}${whenTag}</span></div>` +
        `<div class="probe-q">${escapeHtml(p.question)}</div>` +
        `<div class="probe-a">${escapeHtml(p.answer)}</div>`;
      body.appendChild(card);
    }
  }

  function updateComposer() {
    if (!state.humanRole) {
      composerEl.hidden = true;
      return;
    }
    composerEl.hidden = false;
    $("role-chip").textContent = state.humanRole;
    inputEl.disabled = state.done;
    if (state.pending) {
      composerEl.dataset.state = "active";
      sendBtn.disabled = false;
      $("composer-hint").textContent = `YOUR TURN · 轮到 ${state.pending.role} 出手（Enter 发送）`;
      if (document.activeElement !== inputEl) {
        inputEl.focus();
      }
    } else {
      composerEl.dataset.state = "idle";
      sendBtn.disabled = true;
      const hint = state.done
        ? "SHOW'S OVER · 实验已结束"
        : state.paused
          ? "PAUSED · 实验已暂停"
          : state.waking.size
            ? `等待 ${Array.from(state.waking).join("、")} 行动中…`
            : "等待下一回合…";
      $("composer-hint").textContent = hint;
    }
  }

  function updateStatus() {
    $("round-badge").textContent = `ROUND ${state.round}`;
    if (state.done) {
      $("status-text").textContent = "SHOW'S OVER · 实验已结束";
    } else if (state.paused) {
      $("status-text").textContent = `PAUSED · ${state.paused}`;
    } else if (state.pending) {
      $("status-text").textContent = `YOUR TURN · 轮到 ${state.pending.role} 出手`;
    } else if (state.waking.size) {
      $("status-text").textContent = `正在等待 ${Array.from(state.waking).join("、")} 思考…`;
    } else {
      $("status-text").textContent = "运行中";
    }
  }

  async function submitInput() {
    if (!state.pending) return;
    const text = inputEl.value.trim();
    const role = state.pending.role;
    sendBtn.disabled = true;
    const res = await fetch("/api/reply", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ role, text }),
    });
    if (res.ok) {
      inputEl.value = "";
      state.pending = null;
      updateComposer();
      updateStatus();
    } else {
      sendBtn.disabled = false;
    }
  }

  function switchBranch(branchId) {
    if (state.es) {
      state.es.close();
      state.es = null;
    }
    state.branch = branchId;
    state.hasLogEvents = false;
    state.round = 0;
    state.paused = null;
    state.lastSeq = -1;
    state.waking.clear();
    state.done = false;
    state.events = [];
    state.probes = [];
    feedEl.innerHTML = "";
    renderSidebar();
    renderProbes();
    updateComposer();
    updateStatus();

    const es = new EventSource(`/events?branch=${encodeURIComponent(branchId)}`);
    state.es = es;
    es.onmessage = (msg) => {
      const item = JSON.parse(msg.data);
      if (typeof item.seq === "number") {
        if (item.seq <= state.lastSeq) return;
        state.lastSeq = item.seq;
      }
      if (item.kind === "event") {
        appendEvent(item.event);
      } else if (item.kind === "probe") {
        state.probes.push(item.probe);
        renderProbes();
      } else if (item.kind === "need_input") {
        state.pending = { role: item.role, prompt: item.prompt };
        const lastEv = state.events[state.events.length - 1];
        const duplicated =
          lastEv &&
          lastEv.type === "log" &&
          lastEv.data &&
          typeof lastEv.data.text === "string" &&
          lastEv.data.text === item.prompt;
        if (item.prompt && !duplicated) {
          const div = document.createElement("div");
          div.className = "p5-card msg-narrate";
          div.textContent = `[输入提示 → ${item.role}]\n${item.prompt}`;
          feedEl.appendChild(div);
          feedEl.scrollTop = feedEl.scrollHeight;
        }
        renderSidebar();
        updateComposer();
        updateStatus();
      } else if (item.kind === "input_done") {
        state.pending = null;
        renderSidebar();
        updateComposer();
        updateStatus();
      }
    };
  }

  $("view-player").addEventListener("click", () => setView("player"));
  $("view-god").addEventListener("click", () => setView("god"));
  $("theme-btn").addEventListener("click", () => {
    const next = document.documentElement.dataset.theme === "light" ? "dark" : "light";
    if (next === "light") document.documentElement.dataset.theme = "light";
    else delete document.documentElement.dataset.theme;
    try {
      localStorage.setItem("mypi.theme", next);
    } catch {
      // Ignore storage failures in restricted contexts.
    }
  });
  $("probes-btn").addEventListener("click", () => {
    document.body.dataset.probes = document.body.dataset.probes === "open" ? "closed" : "open";
  });
  $("probes-close").addEventListener("click", () => {
    document.body.dataset.probes = "closed";
  });
  sendBtn.addEventListener("click", submitInput);
  inputEl.addEventListener("keydown", (e) => {
    if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault();
      submitInput();
    }
  });

  async function boot() {
    const res = await fetch("/api/meta");
    const data = await res.json();
    state.meta = data.meta;
    const human = state.meta.roles.find((r) => r.human);
    if (human) {
      state.humanRole = human.name;
      state.view = "player";
    } else {
      state.view = "god";
    }
    if (data.pending) {
      state.pending = data.pending;
    }
    setView(state.view);
    const initialBranch = state.meta.branches[0] || "b0";
    switchBranch(initialBranch);
  }

  boot();
})();
