(() => {
  const PALETTE = ["#5686fe", "#22c55e", "#f59e0b", "#ec4899", "#a855f7", "#14b8a6", "#f97316", "#06b6d4"];

  const state = {
    meta: null,
    branch: "b0",
    humanRole: null,
    view: "god",
    tick: 0,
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
    if (ev.type === "narrate") return !ev.to || ev.to === "all" || ev.to === me;
    if (ev.type === "reply") return ev.from === me;
    if (ev.type === "script") {
      const data = ev.data;
      if (data && typeof data === "object" && Array.isArray(data.visible_to)) {
        return data.visible_to.includes("all") || data.visible_to.includes(me);
      }
      return true;
    }
    return ev.type !== "fail";
  }

  function renderFeed() {
    const nearBottom = feedEl.scrollHeight - feedEl.scrollTop - feedEl.clientHeight < 120;
    feedEl.innerHTML = "";
    for (const ev of state.events) {
      if (ev.type === "tick" || ev.type === "done" || !visibleInView(ev)) continue;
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
      li.className = "nav-item";
      const thinking = state.waking.has(r.name) && !(state.pending && state.pending.role === r.name);
      let badge = "";
      if (r.human) badge = `<span class="tag me">你</span>`;
      else if (thinking) badge = `<span class="tag thinking">思考中</span>`;
      li.innerHTML =
        `<span class="dot" style="background:${colorOf(r.name)}"></span>` +
        `<span class="nav-name">${escapeHtml(r.name)}</span>` +
        badge;
      rList.appendChild(li);
      if (state.view === "god" && r.card) {
        const cardEl = document.createElement("div");
        cardEl.className = "role-card-preview";
        cardEl.textContent = r.card;
        rList.appendChild(cardEl);
      }
    }
  }

  function appendEvent(ev) {
    state.events.push(ev);
    if (ev.type === "tick") {
      state.tick = ev.tick;
      state.waking = new Set(ev.wake || []);
      renderSidebar();
      updateComposer();
      updateStatus();
      return;
    }
    if (ev.type === "done") {
      state.done = true;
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

  function buildEventNode(ev) {
    if (ev.type === "narrate") {
      const div = document.createElement("div");
      div.className = "msg-narrate";
      const prefix = ev.to && ev.to !== "all" ? `[旁白 → ${ev.to}]\n` : "[旁白]\n";
      div.textContent = prefix + ev.text;
      return div;
    }

    if (ev.type === "fail") {
      const div = document.createElement("div");
      div.className = "msg-fail";
      div.textContent =
        `[FAIL · Tick ${ev.tick} · ${ev.who} · 第 ${ev.attempt} 次] ` +
        `已回滚 session #${ev.failed_session} → #${ev.next_session}\n${ev.error}`;
      return div;
    }

    if (ev.type === "script") {
      const div = document.createElement("div");
      div.className = "msg-narrate";
      const data = ev.data;
      if (data && typeof data === "object" && typeof data.text === "string") {
        const label = data.label || data.kind || "脚本";
        div.textContent = `[${label}] ${data.text}`;
      } else {
        div.textContent = `[脚本 · Tick ${ev.tick}] ${JSON.stringify(data)}`;
      }
      return div;
    }

    if (ev.type === "reply") {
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
      const tickSpan = document.createElement("span");
      tickSpan.className = "msg-badge";
      tickSpan.textContent = `Tick ${ev.tick}`;
      meta.appendChild(tickSpan);

      const bubble = document.createElement("div");
      bubble.className = "bubble";
      bubble.textContent = ev.text;

      body.appendChild(meta);
      body.appendChild(bubble);
      row.appendChild(av);
      row.appendChild(body);
      return row;
    }

    return null;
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
      card.innerHTML =
        `<div class="probe-head"><span>${escapeHtml(p.who)}</span><span>Tick ${p.tick}</span></div>` +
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
          ? `等待 ${Array.from(state.waking).join("、")} 思考中…`
          : "等待下一回合…";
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
    state.tick = 0;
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
        if (item.prompt) {
          const div = document.createElement("div");
          div.className = "msg-narrate";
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
