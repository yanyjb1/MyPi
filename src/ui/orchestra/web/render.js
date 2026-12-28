(() => {
  const DISPLAY_LOG_KINDS = new Set([
    "public",
    "whisper",
    "radio",
    "phase",
    "ending",
    "broadcast",
    "settlement",
    "ledger",
    "receipt",
  ]);

  function escapeHtml(s) {
    return String(s).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
  }

  function isDisplayLog(ev) {
    if (!ev || ev.type !== "log" || !ev.data || typeof ev.data !== "object") return false;
    if ("type" in ev.data) return false;
    return DISPLAY_LOG_KINDS.has(ev.data.kind);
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

  function formatCompactValue(v) {
    if (v === null || v === undefined) return "";
    if (typeof v === "string") return v;
    if (typeof v === "number" || typeof v === "boolean") return String(v);
    if (Array.isArray(v)) return v.map(formatCompactValue).join(", ");
    return JSON.stringify(v);
  }

  function appendMentionText(container, text) {
    const src = String(text ?? "");
    const re = /([@＠][^\s:：,，。!！?？;；()（）\[\]【】]+)/g;
    let last = 0;
    let m;
    while ((m = re.exec(src)) !== null) {
      if (m.index > last) {
        container.appendChild(document.createTextNode(src.slice(last, m.index)));
      }
      const chip = document.createElement("span");
      chip.className = "mention-chip";
      chip.textContent = m[1];
      container.appendChild(chip);
      last = m.index + m[0].length;
    }
    if (last < src.length) {
      container.appendChild(document.createTextNode(src.slice(last)));
    }
  }

  function buildSpeechRow(ctx, from, text, round, badgeText, extraClass) {
    const row = document.createElement("div");
    const isMe = ctx.humanRole && from === ctx.humanRole;
    row.className = "msg-row" + (isMe ? " me" : "") + (extraClass ? ` ${extraClass}` : "");

    const av = document.createElement("div");
    av.className = "avatar";
    av.style.background = ctx.colorOf(from);
    av.textContent = from.slice(0, 2);

    const body = document.createElement("div");
    body.className = "msg-body";

    const meta = document.createElement("div");
    meta.className = "msg-meta";
    const nameSpan = document.createElement("span");
    nameSpan.className = "speaker-ribbon";
    nameSpan.style.setProperty("--speaker-color", ctx.colorOf(from));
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
    appendMentionText(bubble, text);

    body.appendChild(meta);
    body.appendChild(bubble);
    row.appendChild(av);
    row.appendChild(body);
    return row;
  }

  function buildCompactLog(tag, summary, detail) {
    const div = document.createElement("div");
    div.className = "p5-card msg-log-compact";
    const head = document.createElement("div");
    head.className = "log-compact-head";
    const badge = document.createElement("span");
    badge.className = "log-compact-tag";
    badge.textContent = tag;
    const title = document.createElement("span");
    title.className = "log-compact-summary";
    title.textContent = summary;
    head.appendChild(badge);
    head.appendChild(title);
    div.appendChild(head);
    if (detail) {
      const body = document.createElement("div");
      body.className = "log-compact-body";
      body.textContent = detail;
      div.appendChild(body);
    }
    return div;
  }

  function buildBatonLogNode(ev, data) {
    const round = ev.round ?? data.round ?? 0;
    const t = data.type;

    if (t === "retry_error") {
      const div = document.createElement("div");
      div.className = "p5-card msg-fail";
      div.textContent = `[重试报错 · R${round} · ${data.role || "?"}] ${data.error || ""}`;
      return div;
    }

    if (t === "action") {
      const actor = data.actor || "?";
      const kind = data.kind || "动作";
      const slots = data.slots && typeof data.slots === "object" ? data.slots : {};
      const targetKey = ["目标", "被批", "to", "target"].find((k) => slots[k] !== undefined);
      const bodyKey = ["内容", "理由", "text", "content", "message"].find(
        (k) => slots[k] !== undefined,
      );
      const target = targetKey ? ` → ${formatCompactValue(slots[targetKey])}` : "";
      const extras = Object.entries(slots)
        .filter(([k]) => k !== targetKey && k !== bodyKey)
        .map(([k, v]) => `${k}=${formatCompactValue(v)}`);
      const extraText = extras.length ? ` · ${extras.join(" · ")}` : "";
      const detail = bodyKey ? formatCompactValue(slots[bodyKey]) : "";
      return buildCompactLog(`动作 · R${round}`, `${actor} · ${kind}${target}${extraText}`, detail);
    }

    if (t === "relation") {
      const summary = `${data.relation || "关系"} (${data.op || ""}) ${data.from || "?"} → ${formatCompactValue(data.to)}`;
      return buildCompactLog(`关系 · R${round}`, summary, "");
    }

    if (t === "unmatched") {
      const items = Array.isArray(data.items) ? data.items : [];
      const text = items
        .map((it) => `${it.role || "?"}: ${(it.lines || []).join(" / ")}`)
        .join("\n");
      return buildCompactLog(`未匹配 · R${round}`, `${items.length} 条未命中语法`, text);
    }

    if (t === "missing_required") {
      const items = Array.isArray(data.items) ? data.items : [];
      const text = items
        .map((it) => `${it.role || "?"}: 缺少 ${(it.missing || []).join("、")}`)
        .join("\n");
      return buildCompactLog(`缺必填 · R${round}`, `${items.length} 项缺失`, text);
    }

    if (t === "wake_skipped" || t === "say_skipped") {
      const label = t === "wake_skipped" ? `跳过唤醒 · R${round}` : `跳过发言 · R${round}`;
      const prefix = data.to ? `→ ${data.to} · ` : "";
      return buildCompactLog(label, `${prefix}${data.reason || ""}`, "");
    }

    if (typeof data.text === "string") {
      const div = document.createElement("div");
      div.className = "p5-card msg-narrate";
      div.textContent = `[${data.label || t || "日志"}] ${data.text}`;
      return div;
    }

    const pairs = Object.entries(data)
      .filter(([k]) => k !== "type" && k !== "round")
      .map(([k, v]) => `${k}=${formatCompactValue(v)}`);
    return buildCompactLog(`${t || "记录"} · R${round}`, pairs.join(" · "), "");
  }

  function buildLogNode(ctx, ev) {
    const data = ev.data;
    if (!data || typeof data !== "object") {
      const div = document.createElement("div");
      div.className = "p5-card msg-narrate";
      div.textContent = `[日志 · R${ev.round}] ${JSON.stringify(data)}`;
      return div;
    }

    if ("type" in data) {
      return buildBatonLogNode(ev, data);
    }

    const kind = data.kind || "";
    if (kind === "public" && typeof data.from === "string" && typeof data.text === "string") {
      return buildSpeechRow(ctx, data.from, data.text, ev.round, "公屏", "is-public");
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

    if (typeof data.text === "string") {
      const div = document.createElement("div");
      div.className = "p5-card msg-narrate";
      div.textContent = `[${data.label || kind || "日志"}] ${data.text}`;
      return div;
    }

    return buildBatonLogNode(ev, data);
  }

  function buildEventNode(ctx, ev) {
    if (ev.type === "round") {
      const div = document.createElement("div");
      div.className = "round-divider";
      div.innerHTML = `<span class="round-divider-tag">ROUND ${escapeHtml(ev.round)}</span>`;
      return div;
    }

    if (ev.type === "done") {
      const card = document.createElement("div");
      card.className = "p5-card msg-ending";
      const reason = ev.reason ? `结束原因：${ev.reason}` : "实验已结束";
      card.innerHTML =
        `<div class="banner-head"><span class="banner-tag">SHOW'S OVER · R${escapeHtml(ev.round)}</span></div>` +
        `<div class="banner-body">${escapeHtml(reason)}</div>`;
      return card;
    }

    if (ev.type === "say") {
      if (!ev.to || ev.to === "all") {
        const card = document.createElement("div");
        card.className = "p5-card msg-broadcast";
        const head = document.createElement("div");
        head.className = "broadcast-head";
        head.textContent = `全体公告 · R${ev.round}`;
        const body = document.createElement("div");
        body.className = "broadcast-body";
        appendMentionText(body, ev.text);
        card.appendChild(head);
        card.appendChild(body);
        return card;
      }
      const card = document.createElement("div");
      card.className = "p5-card msg-secret is-radio";
      const head = document.createElement("div");
      head.className = "secret-head";
      head.innerHTML =
        `<span class="skew-tag">定向消息</span>` +
        `<span class="secret-route">▶ ${escapeHtml(ev.to)}</span>` +
        `<span class="msg-tick">R${escapeHtml(ev.round)}</span>`;
      const body = document.createElement("div");
      body.className = "secret-body";
      appendMentionText(body, ev.text);
      card.appendChild(head);
      card.appendChild(body);
      return card;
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
      return buildLogNode(ctx, ev);
    }

    if (ev.type === "reply") {
      const isMe = ctx.humanRole && ev.from === ctx.humanRole;
      if (isMe) {
        return buildSpeechRow(ctx, ev.from, ev.text, ev.round, "你的指令", "");
      }
      if (ctx.hasLogEvents) {
        const thoughts = extractInnerThoughts(ev.text);
        if (!thoughts) return null;
        return buildSpeechRow(ctx, ev.from, thoughts, ev.round, "心里话", "is-raw");
      }
      return buildSpeechRow(ctx, ev.from, ev.text, ev.round, "发言", "");
    }

    return null;
  }

  function buildProbeCard(p) {
    const card = document.createElement("div");
    card.className = "probe-card";
    const whenTag = p.when ? ` · ${escapeHtml(p.when)}` : "";
    card.innerHTML =
      `<div class="probe-head"><span class="probe-who">${escapeHtml(p.who)}</span><span>R${p.round}${whenTag}</span></div>` +
      `<div class="probe-q">${escapeHtml(p.question)}</div>` +
      `<div class="probe-a">${escapeHtml(p.answer)}</div>`;
    return card;
  }

  window.OrchRender = {
    escapeHtml,
    isDisplayLog,
    buildEventNode,
    buildProbeCard,
  };
})();
