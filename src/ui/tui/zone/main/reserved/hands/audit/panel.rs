// Approval panel state, key handling, syntax-highlighted wrapped command scrolling and centered auto-width rendering.

use std::cell::Cell;
use std::collections::VecDeque;

use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};

use crate::ui::tui::action::{Key, KeyCode};
use crate::ui::tui::text::display_width;
use crate::ui::tui::theme::{Accent, Syntax};
use crate::ui::tui::zone::Claim;
use crate::ui::tui::zone::main::desk::{AuditAsk, Reply};
use crate::ui::tui::zone::main::reserved::hand::{
    Hand, MAX_ROWS, Report, alt, alt_shifted, key, shifted,
};
use crate::ui::tui::zone::main::reserved::hands::render::{Align, block, clip, muted};

// One user decision emitted by the approval panel for the desk to post upstream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Out {
    Decide {
        id: String,
        decision: &'static str,
        reason: Option<String>,
    },
}

const KEYS_IDLE: &[Claim] = &[
    key(KeyCode::Up),
    key(KeyCode::Down),
    key(KeyCode::Esc),
    key(KeyCode::Char('y')),
    key(KeyCode::Char('1')),
    key(KeyCode::Char('s')),
    key(KeyCode::Char('S')),
    shifted(KeyCode::Char('S')),
    key(KeyCode::Char('2')),
    key(KeyCode::Char('Y')),
    shifted(KeyCode::Char('Y')),
    key(KeyCode::Char('3')),
    key(KeyCode::Char('n')),
    key(KeyCode::Char('N')),
    shifted(KeyCode::Char('N')),
    key(KeyCode::Char('4')),
    key(KeyCode::Char('d')),
    key(KeyCode::Char('5')),
    key(KeyCode::Char('D')),
    shifted(KeyCode::Char('D')),
    key(KeyCode::Char('6')),
    alt(KeyCode::Char('4')),
    alt(KeyCode::Char('5')),
    alt(KeyCode::Char('6')),
    alt(KeyCode::Char('n')),
    alt(KeyCode::Char('d')),
    alt(KeyCode::Char('N')),
    alt_shifted(KeyCode::Char('N')),
];

// While the user is typing a deny reason in the bottom editor, release bare letters/digits back to the editor.
const KEYS_WITH_TEXT: &[Claim] = &[
    key(KeyCode::Up),
    key(KeyCode::Down),
    key(KeyCode::Esc),
    alt(KeyCode::Char('4')),
    alt(KeyCode::Char('5')),
    alt(KeyCode::Char('6')),
    alt(KeyCode::Char('n')),
    alt(KeyCode::Char('d')),
    alt(KeyCode::Char('N')),
    alt_shifted(KeyCode::Char('N')),
];

#[derive(Debug, Default)]
pub struct AuditHand {
    queue: VecDeque<AuditAsk>,
    scroll: usize,
    max_scroll: Cell<usize>,
    out: Vec<Out>,
    syntax: Syntax,
    reason: String,
}

impl AuditHand {
    pub fn set_syntax(&mut self, syntax: Syntax) {
        self.syntax = syntax;
    }

    pub(in crate::ui::tui::zone::main::reserved) fn keys(&self) -> &'static [Claim] {
        if self.reason.trim().is_empty() {
            KEYS_IDLE
        } else {
            KEYS_WITH_TEXT
        }
    }

    // Queue one incoming approval request; duplicate ids are ignored.
    pub fn push(&mut self, ask: AuditAsk) {
        if self.queue.iter().any(|item| item.id == ask.id) {
            return;
        }
        self.queue.push_back(ask);
    }

    // Remove an approval that was resolved (by this client, another viewer, or an interrupt).
    pub fn done(&mut self, id: &str) {
        let was_front = self.queue.front().is_some_and(|item| item.id == id);
        self.queue.retain(|item| item.id != id);
        if was_front {
            self.scroll = 0;
        }
    }

    pub fn drain(&mut self) -> Vec<Out> {
        std::mem::take(&mut self.out)
    }

    pub fn reset(&mut self) {
        self.queue.clear();
        self.scroll = 0;
        self.out.clear();
        self.reason.clear();
    }

    fn decide(&mut self, decision: &'static str, with_reason: bool) -> Option<Reply> {
        let front = self.queue.pop_front()?;
        self.scroll = 0;
        let trimmed = self.reason.trim();
        let reason = if with_reason && !trimmed.is_empty() {
            Some(trimmed.to_string())
        } else {
            None
        };
        let clear = reason.is_some();
        self.out.push(Out::Decide {
            id: front.id,
            decision,
            reason,
        });
        clear.then_some(Reply::Clear)
    }
}

impl Hand for AuditHand {
    fn arrived(&mut self) {
        self.scroll = 0;
    }

    fn report(&self) -> Report {
        Report {
            rows: MAX_ROWS,
            keys: self.keys(),
        }
    }

    fn stays(&self) -> bool {
        !self.queue.is_empty()
    }

    fn text(&mut self, text: &str, _cursor: usize) {
        self.reason.clear();
        self.reason.push_str(text);
    }

    fn on_key(&mut self, key: &Key) -> Option<Reply> {
        let has_pattern = self
            .queue
            .front()
            .is_some_and(|ask| !ask.patterns.is_empty());
        if key.mods.alt {
            return match key.code {
                KeyCode::Char('n') | KeyCode::Char('4') => self.decide("deny", true),
                KeyCode::Char('d') | KeyCode::Char('5') if has_pattern => {
                    self.decide("deny_session", true)
                }
                KeyCode::Char('N') | KeyCode::Char('6') if has_pattern => {
                    self.decide("deny_project", true)
                }
                _ => None,
            };
        }
        match key.code {
            KeyCode::Up => {
                self.scroll = self.scroll.saturating_sub(1);
            }
            KeyCode::Down => {
                self.scroll = self.scroll.saturating_add(1).min(self.max_scroll.get());
            }
            KeyCode::Char('y') | KeyCode::Char('1') => {
                self.decide("allow", false);
            }
            KeyCode::Char('s') | KeyCode::Char('S') | KeyCode::Char('2') if has_pattern => {
                self.decide("allow_session", false);
            }
            KeyCode::Char('Y') | KeyCode::Char('3') if has_pattern => {
                self.decide("allow_project", false);
            }
            KeyCode::Char('n') | KeyCode::Char('4') | KeyCode::Esc => {
                self.decide("deny", false);
            }
            KeyCode::Char('d') | KeyCode::Char('D') | KeyCode::Char('5') if has_pattern => {
                self.decide("deny_session", false);
            }
            KeyCode::Char('N') | KeyCode::Char('6') if has_pattern => {
                self.decide("deny_project", false);
            }
            _ => {}
        }
        None
    }

    fn draw(&self, width: u16, rows: u16, _accent: &Accent) -> Vec<Line<'static>> {
        let Some(ask) = self.queue.front() else {
            return Vec::new();
        };
        let total_rows = usize::from(rows);
        if total_rows == 0 {
            return Vec::new();
        }
        let max_w = usize::from(width).max(1);

        let pattern_line =
            (!ask.patterns.is_empty()).then(|| format!("pattern: {}", ask.patterns.join(", ")));

        // Symmetric two-column action rows: allow (1/2/3) left-aligned, deny (4/5/6) right-aligned.
        let mut pairs: Vec<(&'static str, &'static str)> = Vec::with_capacity(3);
        pairs.push(("allow this time (y/1)", "deny this time (n/4/esc)"));
        if !ask.patterns.is_empty() {
            pairs.push(("allow this session (s/2)", "deny this session (d/5)"));
            pairs.push(("allow in project (Y/3)", "deny in project (N/6)"));
        }
        const COL_GAP: usize = 4;
        let min_two_col_w = pairs
            .iter()
            .map(|(l, r)| display_width(l) + COL_GAP + display_width(r))
            .max()
            .unwrap_or(0);
        let split_cols = min_two_col_w <= max_w;
        let option_row_count = if split_cols {
            pairs.len()
        } else {
            pairs.len() * 2
        };

        let queue_tag = if self.queue.len() > 1 {
            format!(" [1/{}]", self.queue.len())
        } else {
            String::new()
        };
        let base_head = format!("{} · {}{}", ask.tool, ask.reasons, queue_tag);

        // Compute natural width from header, pattern hint, option rows and command lines, then center within strip.
        let mut natural = display_width(&base_head);
        if let Some(p) = &pattern_line {
            natural = natural.max(display_width(p));
        }
        if split_cols {
            natural = natural.max(min_two_col_w);
        } else {
            for (l, r) in &pairs {
                natural = natural.max(display_width(l)).max(display_width(r));
            }
        }
        const REASON_HINT: &str = "alt + deny key: send input as reason";
        natural = natural.max(display_width(REASON_HINT));
        for raw_line in ask.detail.lines() {
            natural = natural.max(display_width(raw_line));
        }
        natural = natural.max(display_width(&base_head) + 14);
        let placed = block(Align::Center, max_w, natural);
        let pad = " ".repeat(placed.lead);

        // Highlight and wrap every logical command line to `placed.width`.
        let mut cmd_lines: Vec<Vec<(String, Option<Color>)>> = Vec::new();
        for (idx, raw_line) in ask.detail.lines().enumerate() {
            let colored = paint_line(raw_line, idx + 1, &ask.spans, &self.syntax);
            cmd_lines.extend(wrap_colored(&colored, placed.width));
        }
        if cmd_lines.is_empty() {
            cmd_lines.push(Vec::new());
        }

        // Row budget: 1 header row + optional pattern row + option rows + 1 centered hint row; remaining rows scroll the command.
        let footer_rows = usize::from(pattern_line.is_some()) + option_row_count + 1;
        let fixed_rows = 1 + footer_rows;
        let cmd_rows = total_rows.saturating_sub(fixed_rows).max(1);
        let max_scroll = cmd_lines.len().saturating_sub(cmd_rows);
        self.max_scroll.set(max_scroll);
        let offset = self.scroll.min(max_scroll);
        let visible_end = (offset + cmd_rows).min(cmd_lines.len());

        let head_text = if cmd_lines.len() > cmd_rows {
            format!(
                "{}  ↑/↓ {}-{}/{}",
                base_head,
                offset + 1,
                visible_end,
                cmd_lines.len()
            )
        } else {
            base_head
        };

        let mut out: Vec<Line<'static>> = Vec::with_capacity(total_rows);
        out.push(muted(format!("{pad}{}", clip(&head_text, placed.width))));

        for segs in &cmd_lines[offset..visible_end] {
            let seg_w: usize = segs.iter().map(|(t, _)| display_width(t)).sum();
            let center_lead = placed.lead + placed.width.saturating_sub(seg_w) / 2;
            let mut spans = Vec::with_capacity(segs.len() + 1);
            if center_lead > 0 {
                spans.push(Span::raw(" ".repeat(center_lead)));
            }
            for (text, color) in segs {
                spans.push(match color {
                    Some(c) => Span::styled(text.clone(), Style::new().fg(*c)),
                    None => Span::raw(text.clone()),
                });
            }
            out.push(Line::from(spans));
        }
        let shown_cmd = visible_end - offset;
        for _ in shown_cmd..cmd_rows {
            if out.len() + footer_rows < total_rows {
                out.push(Line::default());
            }
        }

        if let Some(p) = pattern_line {
            out.push(muted(format!("{pad}{}", clip(&p, placed.width))));
        }

        if split_cols {
            for (left, right) in &pairs {
                let gap = placed
                    .width
                    .saturating_sub(display_width(left) + display_width(right));
                let row = format!("{left}{}{right}", " ".repeat(gap));
                out.push(Line::from(Span::raw(format!(
                    "{pad}{}",
                    clip(&row, placed.width)
                ))));
            }
        } else {
            for (left, _) in &pairs {
                out.push(Line::from(Span::raw(format!(
                    "{pad}{}",
                    clip(left, placed.width)
                ))));
            }
            for (_, right) in &pairs {
                out.push(Line::from(Span::raw(format!(
                    "{pad}{}",
                    clip(right, placed.width)
                ))));
            }
        }

        let hint_text = clip(REASON_HINT, max_w);
        let hint_lead = max_w.saturating_sub(display_width(&hint_text)) / 2;
        out.push(muted(format!("{}{hint_text}", " ".repeat(hint_lead))));

        out
    }

    fn left(&mut self) {
        self.scroll = 0;
    }
}

// Paint one 1-based line using UTF-16 span coordinates into merged `(text, color)` segments.
fn paint_line(
    text: &str,
    line_no: usize,
    all: &[(usize, usize, usize, String)],
    syntax: &Syntax,
) -> Vec<(String, Option<Color>)> {
    let mut line_spans: Vec<(usize, usize, Color)> = all
        .iter()
        .filter(|(ln, _, _, _)| *ln == line_no)
        .filter_map(|(_, from, to, ink)| Some((*from, *to, syntax.color(ink)?)))
        .collect();
    if line_spans.is_empty() {
        return vec![(text.to_string(), None)];
    }
    line_spans.sort_by_key(|&(from, _, _)| from);

    // Map UTF-16 unit index -> UTF-8 byte offset.
    let mut map = Vec::with_capacity(text.len() + 1);
    for (byte_at, ch) in text.char_indices() {
        for _ in 0..ch.len_utf16() {
            map.push(byte_at);
        }
    }
    map.push(text.len());
    let to_byte = |u: usize| map.get(u).or_else(|| map.last()).copied().unwrap_or(0);

    let mut out: Vec<(String, Option<Color>)> = Vec::new();
    let mut at = 0usize;
    let end_of_line = text.len();
    for (from, to, color) in line_spans {
        let start = to_byte(from).min(end_of_line).max(at);
        let end = to_byte(to).min(end_of_line);
        if end <= start {
            continue;
        }
        push_seg(&mut out, &text[at..start], None);
        push_seg(&mut out, &text[start..end], Some(color));
        at = end;
    }
    push_seg(&mut out, &text[at..], None);
    out
}

fn push_seg(out: &mut Vec<(String, Option<Color>)>, piece: &str, color: Option<Color>) {
    if piece.is_empty() {
        return;
    }
    if let Some((last_text, last_color)) = out.last_mut()
        && *last_color == color
    {
        last_text.push_str(piece);
        return;
    }
    out.push((piece.to_string(), color));
}

// Wrap a sequence of colored text segments to fit within `max_w` display columns per visual line.
fn wrap_colored(
    segs: &[(String, Option<Color>)],
    max_w: usize,
) -> Vec<Vec<(String, Option<Color>)>> {
    let max_w = max_w.max(1);
    let mut lines: Vec<Vec<(String, Option<Color>)>> = Vec::new();
    let mut cur: Vec<(String, Option<Color>)> = Vec::new();
    let mut used = 0usize;

    for (text, color) in segs {
        for ch in text.chars() {
            let mut buf = [0u8; 4];
            let s = ch.encode_utf8(&mut buf);
            let cw = display_width(s);
            if used > 0 && used + cw > max_w {
                lines.push(std::mem::take(&mut cur));
                used = 0;
            }
            push_seg(&mut cur, s, *color);
            used += cw;
        }
    }
    lines.push(cur);
    lines
}
