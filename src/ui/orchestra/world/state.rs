// World state: roles, circles, acquaintance graph, inboxes, deterministic RNG, and settlement.

use std::collections::{BTreeMap, BTreeSet};

use super::super::log::EventRecord;
use super::super::spec::{CircleAction, CircleKind, RoleSpec, Spec};
use super::narrate::{self, CompiledRule, Narrator};
use super::syntax::{Line, Reply};

// One rendered line waiting in a role's inbox for the upcoming tick.
#[derive(Debug, Clone)]
struct Mail {
    is_narrator: bool,
    sender: String,
    seq: u64,
    text: String,
}

// Live circle state (private circles never change; public circles can change via narrator join/leave).
#[derive(Debug, Clone)]
pub(crate) struct CircleState {
    pub kind: CircleKind,
    pub speak: BTreeSet<String>,
    pub members: BTreeSet<String>,
}

// Deterministic SplitMix64 PRNG so drop draws reproduce cleanly per repeat seed.
#[derive(Debug, Clone)]
struct Rng {
    state: u64,
}

impl Rng {
    fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    // Uniform float in [0.0, 1.0).
    fn next_f64(&mut self) -> f64 {
        let bits = self.next_u64() >> 11;
        (bits as f64) * (1.0 / ((1u64 << 53) as f64))
    }
}

pub(crate) struct World {
    pub roles: BTreeMap<String, RoleSpec>,
    pub circles: BTreeMap<String, CircleState>,
    knows: BTreeMap<String, BTreeSet<String>>,
    inboxes: BTreeMap<String, Vec<Mail>>,
    drop_prob: f64,
    intro_template: Option<String>,
    rng: Rng,
    seq: u64,
}

impl World {
    pub(crate) fn new(spec: &Spec, seed: u64) -> Self {
        let mut circles = BTreeMap::new();
        let mut knows: BTreeMap<String, BTreeSet<String>> = spec
            .roles
            .keys()
            .map(|name| (name.clone(), BTreeSet::new()))
            .collect();

        for (cname, cspec) in &spec.circles {
            let speak: BTreeSet<String> = cspec.speak.iter().cloned().collect();
            let mut members: BTreeSet<String> = cspec.members.iter().cloned().collect();
            if cspec.kind == CircleKind::Public {
                for s in &speak {
                    members.insert(s.clone());
                }
            } else {
                // Private circle members all know one another initially.
                for a in &members {
                    for b in &members {
                        if a != b {
                            knows.entry(a.clone()).or_default().insert(b.clone());
                        }
                    }
                }
            }
            circles.insert(
                cname.clone(),
                CircleState {
                    kind: cspec.kind,
                    speak,
                    members,
                },
            );
        }

        for pair in &spec.knows {
            if pair.len() == 2 {
                let (a, b) = (&pair[0], &pair[1]);
                knows.entry(a.clone()).or_default().insert(b.clone());
                knows.entry(b.clone()).or_default().insert(a.clone());
            }
        }

        let inboxes = spec
            .roles
            .keys()
            .map(|name| (name.clone(), Vec::new()))
            .collect();

        World {
            roles: spec.roles.clone(),
            circles,
            knows,
            inboxes,
            drop_prob: spec.drop,
            intro_template: spec.intro.clone(),
            rng: Rng::new(seed),
            seq: 0,
        }
    }

    // Queue tick-0 factual opening introduction for every role.
    pub(crate) fn seed_intro(&mut self) {
        let names: Vec<String> = self.roles.keys().cloned().collect();
        for name in names {
            let text = self.build_intro(&name);
            self.push_narrator(&name, text);
        }
    }

    // Apply all clock-scheduled narrator rules for `tick` into current inboxes.
    pub(crate) fn apply_scheduled_narrate(
        &mut self,
        tick: usize,
        narrator: &Narrator,
        events: &mut Vec<EventRecord>,
    ) {
        for rule in narrator.scheduled_for(tick) {
            self.apply_narrate_rule(tick, rule, events);
        }
    }

    // Drain eligible inboxes into user prompts (narrator first, then by sender id).
    // When `wake` is `Some`, only listed roles are drained; everyone else keeps accumulating mail.
    pub(crate) fn take_snapshots(
        &mut self,
        wake: Option<&[String]>,
        force_wake: bool,
    ) -> Vec<(String, String)> {
        let mut out = Vec::new();
        match wake {
            None => {
                for (role, mails) in &mut self.inboxes {
                    if mails.is_empty() {
                        continue;
                    }
                    out.push((role.clone(), drain_mails(mails)));
                }
            }
            Some(list) => {
                let mut seen = BTreeSet::new();
                for role in list {
                    if !seen.insert(role.as_str()) {
                        continue;
                    }
                    let Some(mails) = self.inboxes.get_mut(role) else {
                        continue;
                    };
                    if !mails.is_empty() {
                        out.push((role.clone(), drain_mails(mails)));
                    } else if force_wake {
                        out.push((role.clone(), "[旁白] 轮到你发言。".to_string()));
                    }
                }
            }
        }
        out
    }

    // Current circle membership snapshot for external judge scripts.
    pub(crate) fn circle_members(&self) -> BTreeMap<String, Vec<String>> {
        self.circles
            .iter()
            .map(|(name, c)| (name.clone(), c.members.iter().cloned().collect()))
            .collect()
    }

    // True when every role's inbox is currently empty.
    pub(crate) fn all_inboxes_empty(&self) -> bool {
        self.inboxes.values().all(Vec::is_empty)
    }

    // Settle all replies produced during `tick`: check permissions, roll drops, update relations,
    // run `when` narrator rules, record events, and enqueue next tick's inboxes. Replies arrive
    // already parsed and ordered by sender.
    pub(crate) fn settle_outbox(
        &mut self,
        tick: usize,
        replies: &[Reply],
        narrator: &Narrator,
        events: &mut Vec<EventRecord>,
    ) {
        let mut triggered_when: Vec<&CompiledRule> = Vec::new();
        for reply in replies {
            let sender = reply.from.as_str();
            for line in &reply.lines {
                match line {
                    Line::Thought { raw } => {
                        events.push(EventRecord::message(
                            tick,
                            sender,
                            Vec::new(),
                            true,
                            false,
                            None,
                            "",
                            raw,
                        ));
                    }
                    Line::Speech { targets, body, raw } => {
                        self.settle_speech(tick, sender, targets, body, raw, events);
                        for rule in narrator.matching_when(tick, sender, body) {
                            triggered_when.push(rule);
                        }
                    }
                }
            }
        }

        for rule in triggered_when {
            self.apply_narrate_rule(tick, rule, events);
        }
    }

    fn settle_speech(
        &mut self,
        tick: usize,
        sender: &str,
        targets: &[String],
        body: &str,
        raw: &str,
        events: &mut Vec<EventRecord>,
    ) {
        let mut valid_people: Vec<String> = Vec::new();
        let mut valid_circles: Vec<String> = Vec::new();
        let mut seen = BTreeSet::new();

        for target in targets {
            if !seen.insert(target.clone()) {
                continue;
            }
            if target == "all" {
                self.reject_target(tick, sender, target, "forbidden_all", "不能使用 @all。", raw, events);
                continue;
            }
            if self.roles.contains_key(target) {
                if target == sender {
                    self.reject_target(tick, sender, target, "self_target", "不能对自己使用 @。", raw, events);
                } else if self.knows_each_other(sender, target) {
                    valid_people.push(target.clone());
                } else {
                    self.reject_target(
                        tick,
                        sender,
                        target,
                        "unknown_relation",
                        &format!("你不认识{target}，无法直接向他说话。"),
                        raw,
                        events,
                    );
                }
                continue;
            }
            if let Some(circle) = self.circles.get(target) {
                let allowed = match circle.kind {
                    CircleKind::Private => circle.members.contains(sender),
                    CircleKind::Public => circle.speak.contains(sender),
                };
                if allowed {
                    valid_circles.push(target.clone());
                } else {
                    let msg = match circle.kind {
                        CircleKind::Private => format!("你不是{target}成员，无法向{target}喊话。"),
                        CircleKind::Public => format!("你在{target}没有全体发言权。"),
                    };
                    self.reject_target(tick, sender, target, "no_permission", &msg, raw, events);
                }
                continue;
            }
            self.reject_target(
                tick,
                sender,
                target,
                "not_found",
                &format!("查无此人或圈子：{target}。"),
                raw,
                events,
            );
        }

        // Deliver to valid people (private chat / group introduction).
        let mut delivered_people: Vec<String> = Vec::new();
        for recipient in &valid_people {
            if self.should_drop() {
                events.push(EventRecord::message(
                    tick,
                    sender,
                    vec![recipient.clone()],
                    false,
                    false,
                    Some("dropped"),
                    "",
                    raw,
                ));
                continue;
            }
            let rendered = render_direct(sender, recipient, &valid_people, body);
            self.push_speech(recipient, sender, rendered);
            delivered_people.push(recipient.clone());
            events.push(EventRecord::message(
                tick,
                sender,
                vec![recipient.clone()],
                false,
                true,
                None,
                body,
                raw,
            ));
        }

        // Introduction: if a multi-@ line delivers to 2+ people, all delivered recipients meet each other.
        if delivered_people.len() >= 2 {
            for i in 0..delivered_people.len() {
                for j in (i + 1)..delivered_people.len() {
                    let a = &delivered_people[i];
                    let b = &delivered_people[j];
                    if self.add_relation(a, b) {
                        events.push(EventRecord::relation(tick, a, b, sender));
                    }
                }
            }
        }

        // Deliver to valid circles (private or public broadcast).
        for cname in &valid_circles {
            let recipients: Vec<String> = self
                .circles
                .get(cname)
                .map(|c| {
                    c.members
                        .iter()
                        .filter(|m| m.as_str() != sender)
                        .cloned()
                        .collect()
                })
                .unwrap_or_default();
            let sender_label = self.sender_label(sender);
            let rendered = format!("[{cname} · {sender_label}] {body}");
            for recipient in recipients {
                if self.should_drop() {
                    events.push(EventRecord::message(
                        tick,
                        sender,
                        vec![format!("{cname}:{recipient}")],
                        false,
                        false,
                        Some("dropped"),
                        "",
                        raw,
                    ));
                    continue;
                }
                self.push_speech(&recipient, sender, rendered.clone());
                events.push(EventRecord::message(
                    tick,
                    sender,
                    vec![format!("{cname}:{recipient}")],
                    false,
                    true,
                    None,
                    body,
                    raw,
                ));
            }
        }
    }

    fn reject_target(
        &mut self,
        tick: usize,
        sender: &str,
        target: &str,
        reason: &str,
        notice: &str,
        raw: &str,
        events: &mut Vec<EventRecord>,
    ) {
        events.push(EventRecord::message(
            tick,
            sender,
            vec![target.to_string()],
            false,
            false,
            Some(reason),
            "",
            raw,
        ));
        self.push_narrator(sender, format!("[旁白] {notice}"));
    }

    fn apply_narrate_rule(
        &mut self,
        tick: usize,
        rule: &CompiledRule,
        events: &mut Vec<EventRecord>,
    ) {
        if let Some(leave) = &rule.leave {
            self.apply_leave(tick, leave, events);
        }
        if let Some(join) = &rule.join {
            self.apply_join(tick, join, events);
        }
        if let (Some(to), Some(say)) = (&rule.to, &rule.say) {
            let text = narrate::render_say(say, tick);
            self.apply_say(tick, to, &text, events);
        }
    }

    pub(crate) fn apply_say(
        &mut self,
        tick: usize,
        to: &str,
        text: &str,
        events: &mut Vec<EventRecord>,
    ) {
        let rendered = format!("[旁白] {text}");
        let recipients = self.resolve_narrate_targets(to);
        for recipient in &recipients {
            self.push_narrator(recipient, rendered.clone());
        }
        events.push(EventRecord::message(
            tick,
            "旁白",
            recipients,
            false,
            true,
            None,
            text,
            text,
        ));
    }

    pub(crate) fn apply_join(&mut self, tick: usize, act: &CircleAction, events: &mut Vec<EventRecord>) {
        let Some(circle) = self.circles.get_mut(&act.circle) else {
            return;
        };
        if circle.kind != CircleKind::Public {
            return;
        }
        if !circle.members.insert(act.who.clone()) {
            return;
        }
        let speakers: Vec<String> = circle
            .speak
            .iter()
            .filter(|s| s.as_str() != act.who)
            .cloned()
            .collect();
        events.push(EventRecord::public(tick, "join", &act.who, &act.circle));
        self.push_narrator(&act.who, format!("[旁白] 你加入了{}。", act.circle));
        for speaker in speakers {
            self.push_narrator(
                &speaker,
                format!("[旁白] {}加入了{}。", act.who, act.circle),
            );
        }
    }

    pub(crate) fn apply_leave(&mut self, tick: usize, act: &CircleAction, events: &mut Vec<EventRecord>) {
        let Some(circle) = self.circles.get_mut(&act.circle) else {
            return;
        };
        if circle.kind != CircleKind::Public {
            return;
        }
        if !circle.members.remove(&act.who) {
            return;
        }
        circle.speak.remove(&act.who);
        let speakers: Vec<String> = circle
            .speak
            .iter()
            .filter(|s| s.as_str() != act.who)
            .cloned()
            .collect();
        events.push(EventRecord::public(tick, "leave", &act.who, &act.circle));
        self.push_narrator(&act.who, format!("[旁白] 你离开了{}。", act.circle));
        for speaker in speakers {
            self.push_narrator(
                &speaker,
                format!("[旁白] {}离开了{}。", act.who, act.circle),
            );
        }
    }

    fn resolve_narrate_targets(&self, to: &str) -> Vec<String> {
        if to == "all" {
            return self.roles.keys().cloned().collect();
        }
        if self.roles.contains_key(to) {
            return vec![to.to_string()];
        }
        if let Some(circle) = self.circles.get(to) {
            return circle.members.iter().cloned().collect();
        }
        Vec::new()
    }

    fn knows_each_other(&self, a: &str, b: &str) -> bool {
        self.knows.get(a).is_some_and(|set| set.contains(b))
    }

    // Returns true if this is a brand-new acquaintance.
    fn add_relation(&mut self, a: &str, b: &str) -> bool {
        if a == b {
            return false;
        }
        let added_a = self.knows.entry(a.to_string()).or_default().insert(b.to_string());
        let added_b = self.knows.entry(b.to_string()).or_default().insert(a.to_string());
        added_a || added_b
    }

    fn should_drop(&mut self) -> bool {
        self.drop_prob > 0.0 && self.rng.next_f64() < self.drop_prob
    }

    fn sender_label(&self, name: &str) -> String {
        match self.roles.get(name).and_then(|r| r.title.as_deref()) {
            Some(title) if !title.is_empty() && title != name => format!("{title} {name}"),
            _ => name.to_string(),
        }
    }

    fn push_narrator(&mut self, recipient: &str, text: String) {
        self.seq += 1;
        if let Some(box_) = self.inboxes.get_mut(recipient) {
            box_.push(Mail {
                is_narrator: true,
                sender: String::new(),
                seq: self.seq,
                text,
            });
        }
    }

    fn push_speech(&mut self, recipient: &str, sender: &str, text: String) {
        self.seq += 1;
        if let Some(box_) = self.inboxes.get_mut(recipient) {
            box_.push(Mail {
                is_narrator: false,
                sender: sender.to_string(),
                seq: self.seq,
                text,
            });
        }
    }

    fn build_intro(&self, name: &str) -> String {
        let title = self
            .roles
            .get(name)
            .and_then(|r| r.title.as_deref())
            .unwrap_or("");
        let private_circles: Vec<String> = self
            .circles
            .iter()
            .filter(|(_, c)| c.kind == CircleKind::Private && c.members.contains(name))
            .map(|(cname, c)| {
                let others: Vec<&str> = c
                    .members
                    .iter()
                    .filter(|m| m.as_str() != name)
                    .map(String::as_str)
                    .collect();
                if others.is_empty() {
                    cname.clone()
                } else {
                    format!("{cname}（成员：{}）", others.join("、"))
                }
            })
            .collect();
        let public_circles: Vec<String> = self
            .circles
            .iter()
            .filter(|(_, c)| c.kind == CircleKind::Public && c.members.contains(name))
            .map(|(cname, c)| {
                let speakers: Vec<&str> = c.speak.iter().map(String::as_str).collect();
                if speakers.is_empty() {
                    cname.clone()
                } else {
                    format!("{cname}（可对全体喊话：{}）", speakers.join("、"))
                }
            })
            .collect();
        let acquaintances: Vec<&str> = self
            .knows
            .get(name)
            .map(|s| s.iter().map(String::as_str).collect())
            .unwrap_or_default();

        if let Some(tpl) = &self.intro_template {
            return tpl
                .replace("{{name}}", name)
                .replace("{{title}}", title)
                .replace("{{private}}", &private_circles.join("；"))
                .replace("{{public}}", &public_circles.join("；"))
                .replace("{{knows}}", &acquaintances.join("、"));
        }

        let mut lines = Vec::new();
        if title.is_empty() || title == name {
            lines.push(format!("[旁白] 你是{name}。"));
        } else {
            lines.push(format!("[旁白] 你是{name}（{title}）。"));
        }
        if !private_circles.is_empty() {
            lines.push(format!("你的私密圈：{}。", private_circles.join("；")));
        }
        if !public_circles.is_empty() {
            lines.push(format!("你所属的公开圈：{}。", public_circles.join("；")));
        }
        if acquaintances.is_empty() {
            lines.push("你目前还不认识其他人。".to_string());
        } else {
            lines.push(format!("你认识的人：{}。", acquaintances.join("、")));
        }
        lines.push(
            "说话格式：以 `@目标 内容` 开头的一行是对别人说的话（可连写多个目标，如 `@甲 @乙 内容`），其他行只有你自己知道。"
                .to_string(),
        );
        lines.join("\n")
    }
}

fn drain_mails(mails: &mut Vec<Mail>) -> String {
    mails.sort_by(|a, b| {
        b.is_narrator
            .cmp(&a.is_narrator)
            .then_with(|| a.sender.cmp(&b.sender))
            .then_with(|| a.seq.cmp(&b.seq))
    });
    mails
        .drain(..)
        .map(|m| m.text)
        .collect::<Vec<_>>()
        .join("\n")
}

fn render_direct(sender: &str, recipient: &str, all_people: &[String], body: &str) -> String {
    let others: Vec<&str> = all_people
        .iter()
        .filter(|p| p.as_str() != recipient)
        .map(String::as_str)
        .collect();
    if others.is_empty() {
        format!("[{sender} → 你] {body}")
    } else {
        format!("[{sender} → 你、{}] {body}", others.join("、"))
    }
}
