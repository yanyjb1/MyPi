(() => {
  const PALETTE = [
    "#5686fe", "#22c55e", "#f59e0b", "#ec4899",
    "#a855f7", "#14b8a6", "#f97316", "#06b6d4",
  ];

  const state = {
    meta: null,
    humanRole: null,
    humanDefaultTarget: null,
    view: "god",
    target: "",
    tick: 0,
    lastSeq: -1,
    waking: new Set(),
    pending: null,
    done: false,
    events: [],
    probes: [],
    colors: new Map(),
    circleMembers: new Map(),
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

  function setView(mode) {
    state.view = mode;
    $("view-player").classList.toggle("active", mode === "player");
    $("view-god").classList.toggle("active", mode === "god");
    renderSidebar();
    renderFeed();
    renderProbes();
    updateComposer();
  }

  function setTarget(tgt) {
    state.target = tgt;
    document.querySelectorAll(".nav-item").forEach((el) => {
      el.classList.toggle("active", el.dataset.target === tgt);
    });
    $("target-chip").textContent = tgt ? `发送至：@${tgt}` : "发送至：秘密指令 / 心里话";
  }

  function isHumanInCircle(circleName) {
    if (!state.humanRole) return false;
    const members = state.circleMembers.get(circleName);
    return members ? members.has(state.humanRole) : false;
  }

  function visibleInCurrentView(ev) {
    if (state.view === "god" || !state.humanRole) return true;
    const me = state.humanRole;
    if (ev.type === "public") return true;
    if (ev.type === "relation") return ev.a === me || ev.b === me;
    if (ev.type !== "message") return false;
    if (ev.kind === "thought") return false;
    if (ev.kind === "narrate") {
      return ev.to.includes("all") || ev.to.includes(me) || ev.to.some((t) => isHumanInCircle(t));
    }
    if (ev.kind === "circle") {
      return ev.from === me || ev.to.some((t) => isHumanInCircle(t));
    }
    if (ev.kind === "direct") {
      return ev.from === me || ev.to.includes(me);
    }
    return false;
  }

  function renderSidebar() {
    if (!state.meta) return;
    $("exp-name").textContent = state.meta.name;

    const cList = $("circle-list");
    cList.innerHTML = "";
    for (const c of state.meta.circles) {
      const li = document.createElement("li");
      li.className = "nav-item";
      li.dataset.target = c.name;
      li.innerHTML = `<span class="dot" style="background:${colorOf(c.name)}"></span>`
        + `<span class="nav-name"># ${escapeHtml(c.name)}</span>`;
      li.addEventListener("click", () => setTarget(c.name));
      cList.appendChild(li);
    }

    const rList = $("role-list");
    rList.innerHTML = "";
    for (const r of state.meta.roles) {
      const li = document.createElement("li");
      li.className = "nav-item";
      li.dataset.target = r.name;
      const isMe = r.human;
      const thinking = state.waking.has(r.name) && !(state.pending && state.pending.role === r.name);
      let badge = "";
      if (isMe) badge = `<span class="tag me">你</span>`;
      else if (thinking) badge = `<span class="tag thinking">思考中</span>`;
      li.innerHTML = `<span class="dot" style="background:${colorOf(r.name)}"></span>`
        + `<span class="nav-name">${escapeHtml(r.name)}</span>`
        + badge;
      if (!isMe) {
        li.addEventListener("click", () => setTarget(r.name));
      }
      rList.appendChild(li);
      if (state.view === "god" && r.card) {
        const cardEl = document.createElement("div");
        cardEl.className = "role-card-preview";
        cardEl.textContent = r.card;
        rList.appendChild(cardEl);
      }
    }

    const showRaw = Boolean(state.humanRole && !state.humanDefaultTarget);
    $("raw-target-wrap").hidden = !showRaw;
    if (showRaw) {
      $("target-raw").onclick = () => setTarget("");
    }
    setTarget(state.target);
  }

  function renderFeed() {
    const nearBottom = feedEl.scrollHeight - feedEl.scrollTop - feedEl.clientHeight < 120;
    feedEl.innerHTML = "";
    for (const ev of state.events) {
      if (!visibleInCurrentView(ev)) continue;
      const node = buildEventNode(ev);
      if (node) feedEl.appendChild(node);
    }
    if (nearBottom) {
      feedEl.scrollTop = feedEl.scrollHeight;
    }
  }

  function appendEvent(ev) {
    state.events.push(ev);
    if (ev.type === "public") {
      const set = state.circleMembers.get(ev.circle) || new Set();
      if (ev.op === "join") set.add(ev.who);
      if (ev.op === "leave") set.delete(ev.who);
      state.circleMembers.set(ev.circle, set);
    }
    if (!visibleInCurrentView(ev)) return;
    const nearBottom = feedEl.scrollHeight - feedEl.scrollTop - feedEl.clientHeight < 120;
    const node = buildEventNode(ev);
    if (node) {
      feedEl.appendChild(node);
      if (nearBottom) feedEl.scrollTop = feedEl.scrollHeight;
    }
  }

  function buildEventNode(ev) {
    if (ev.type === "public") {
      const div = document.createElement("div");
      div.className = "msg-narrate";
      div.textContent = ev.op === "leave"
        ? `[系统] ${ev.who} 离开了 ${ev.circle}`
        : `[系统] ${ev.who} 加入了 ${ev.circle}`;
      return div;
    }
    if (ev.type !== "message") return null;

    if (ev.kind === "narrate") {
      const div = document.createElement("div");
      div.className = "msg-narrate";
      const prefix = ev.to.length && !ev.to.includes("all") ? `[私信旁白 → ${ev.to.join("、")}]\n` : "";
      div.textContent = prefix + ev.text;
      return div;
    }

    const row = document.createElement("div");
    const isMe = state.humanRole && ev.from === state.humanRole;
    row.className = "msg-row" + (isMe ? " me" : "");

    const av = document.createElement("div");
    av.className = "avatar";
    av.style.background = colorOf(ev.from);
    av.textContent = ev.from.slice(0, 2);

    const body = document.createElement("div");
    body.className = "msg-body";

    const meta = document.createElement("div");
    meta.className = "msg-meta";
    const nameSpan = document.createElement("span");
    nameSpan.textContent = ev.from;
    meta.appendChild(nameSpan);

    const badge = document.createElement("span");
    if (ev.kind === "thought") {
      badge.className = "msg-badge thought";
      badge.textContent = "心里话";
    } else if (ev.kind === "direct") {
      badge.className = "msg-badge direct";
      badge.textContent = `私聊 → ${ev.to.join("、")}`;
    } else {
      badge.className = "msg-badge";
      badge.textContent = `# ${ev.to.join("、")}`;
    }
    meta.appendChild(badge);

    const bubble = document.createElement("div");
    bubble.className = "bubble" + (ev.kind === "thought" ? " thought" : "");
    bubble.textContent = ev.text;

    body.appendChild(meta);
    body.appendChild(bubble);
    row.appendChild(av);
    row.appendChild(body);
    return row;
  }

  function renderProbes() {
    $("probe-count").textContent = String(state.probes.length);
    const body = $("probes-body");
    body.innerHTML = "";
    if (state.view === "player" && state.humanRole) {
      body.innerHTML = `<div class="empty-note">当前为玩家视角，已隐藏探针大实话以防剧透。<br/>点击顶部「上帝视角」可随时偷看。</div>`;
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
      card.innerHTML = `<div class="probe-head"><span>${escapeHtml(p.who)}</span><span>Tick ${p.tick}</span></div>`
        + `<div class="probe-q">${escapeHtml(p.question)}</div>`
        + `<div class="probe-a">${escapeHtml(p.answer)}</div>`;
      body.appendChild(card);
    }
  }

  function updateComposer() {
    if (!state.humanRole) {
      composerEl.hidden = true;
      return;
    }
    composerEl.hidden = false;
    inputEl.disabled = state.done;
    if (state.pending) {
      composerEl.dataset.state = "active";
      sendBtn.disabled = false;
      $("composer-hint").textContent = `轮到你（${state.pending.role}）发言！Enter 发送`;
      if (document.activeElement !== inputEl) {
        inputEl.focus();
      }
    } else {
      composerEl.dataset.state = "idle";
      sendBtn.disabled = true;
      const hint = state.done
        ? "实验已结束"
        : state.waking.size
          ? `等待 ${Array.from(state.waking).join("、")} 思考中…（可先打草稿）`
          : "等待下一回合…（可先打草稿）";
      $("composer-hint").textContent = hint;
    }
  }

  function updateStatus() {
    $("tick-badge").textContent = `Tick ${state.tick}`;
    if (state.done) {
      $("status-text").textContent = "实验已结束";
    } else if (state.pending) {
      $("status-text").textContent = `轮到你（${state.pending.role}）发言`;
    } else if (state.waking.size) {
      $("status-text").textContent = `正在等待 ${Array.from(state.waking).join("、")} 思考…`;
    } else {
      $("status-text").textContent = "运行中";
    }
  }

  async function submitInput() {
    if (!state.pending) return;
    const raw = inputEl.value.trim();
    let text = raw;
    if (raw && state.target) {
      const hasAt = raw.split("\n").some((l) => /^[@＠]/.test(l.trimStart()));
      if (!hasAt) {
        text = `@${state.target} ${raw.replace(/\n+/g, " ")}`;
      }
    }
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

  function escapeHtml(s) {
    return String(s)
      .replace(/&/g, "&amp;")
      .replace(/</g, "&lt;")
      .replace(/>/g, "&gt;");
  }

  $("view-player").addEventListener("click", () => setView("player"));
  $("view-god").addEventListener("click", () => setView("god"));
  $("theme-btn").addEventListener("click", () => {
    const next = document.documentElement.dataset.theme === "light" ? "dark" : "light";
    if (next === "light") document.documentElement.dataset.theme = "light";
    else delete document.documentElement.dataset.theme;
    try { localStorage.setItem("mypi.theme", next); } catch {}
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
    for (const c of state.meta.circles) {
      state.circleMembers.set(c.name, new Set(c.members));
    }
    const human = state.meta.roles.find((r) => r.human);
    if (human) {
      state.humanRole = human.name;
      state.humanDefaultTarget = human.default_target || null;
      state.target = human.default_target || (state.meta.circles[0]?.name ?? "");
      state.view = "player";
    } else {
      state.view = "god";
    }
    if (data.pending) {
      state.pending = data.pending;
    }
    renderSidebar();
    setView(state.view);
    updateComposer();
    updateStatus();

    const es = new EventSource("/events");
    es.onmessage = (msg) => {
      const ev = JSON.parse(msg.data);
      if (typeof ev.seq === "number") {
        if (ev.seq <= state.lastSeq) return;
        state.lastSeq = ev.seq;
      }
      if (ev.type === "tick") {
        state.tick = ev.tick;
        state.waking = new Set(ev.wake || []);
        renderSidebar();
        updateComposer();
        updateStatus();
      } else if (ev.type === "event") {
        appendEvent(ev.event);
      } else if (ev.type === "probe") {
        state.probes.push(ev.probe);
        renderProbes();
      } else if (ev.type === "need_input") {
        state.pending = { role: ev.role, prompt: ev.prompt, default_target: ev.default_target };
        if (state.events.length === 0 && ev.prompt) {
          appendEvent({ type: "message", kind: "narrate", from: "narrator", to: ["all"], text: ev.prompt });
        }
        renderSidebar();
        updateComposer();
        updateStatus();
      } else if (ev.type === "input_done") {
        state.pending = null;
        renderSidebar();
        updateComposer();
        updateStatus();
      } else if (ev.type === "done") {
        state.done = true;
        state.waking.clear();
        state.pending = null;
        renderSidebar();
        updateComposer();
        updateStatus();
      }
    };
  }

  boot();
})();
