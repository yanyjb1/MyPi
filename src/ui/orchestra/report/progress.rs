// Minimal per-branch live progress board (one line per branch in TTY) and Ctrl+C summary report.

use std::collections::BTreeMap;
use std::io::{IsTerminal, Write};
use std::path::Path;
use std::sync::{Arc, Mutex};

use unicode_width::UnicodeWidthChar;

use crate::ui::session::Endpoint;

use super::super::checkpoint::Checkpoint;
use super::super::spec::Experiment;

const MAX_FULL_ROWS: usize = 20;
const MAX_ACTIVE_ROWS: usize = 18;

#[derive(Clone)]
enum BranchState {
    Queued,
    Running { round: usize, note: String },
    Done { round: usize },
    Paused { round: usize },
}

struct BoardInner {
    order: Vec<String>,
    states: BTreeMap<String, BranchState>,
    rendered_lines: usize,
    is_tty: bool,
    frozen: bool,
}

pub(crate) struct ProgressBoard {
    zh: bool,
    inner: Mutex<BoardInner>,
}

impl ProgressBoard {
    pub(crate) fn new(exp: &Experiment, lang: &str) -> Arc<Self> {
        let order: Vec<String> = exp.branches.iter().map(|b| b.branch_id.clone()).collect();
        let mut states = BTreeMap::new();
        for id in &order {
            states.insert(id.clone(), BranchState::Queued);
        }
        let zh = lang == "zh";
        let board = Arc::new(Self {
            zh,
            inner: Mutex::new(BoardInner {
                order,
                states,
                rendered_lines: 0,
                is_tty: std::io::stderr().is_terminal(),
                frozen: false,
            }),
        });
        {
            let mut inner = board.inner.lock().unwrap();
            if inner.is_tty && !inner.order.is_empty() {
                redraw_tty(&mut inner, zh);
            }
        }
        board
    }

    fn update(&self, id: &str, state: BranchState, plain_log: Option<String>) {
        let mut inner = self.inner.lock().unwrap();
        if inner.frozen {
            return;
        }
        inner.states.insert(id.to_string(), state);
        if inner.is_tty {
            redraw_tty(&mut inner, self.zh);
        } else if let Some(msg) = plain_log {
            let (done, total) = count_done(&inner);
            eprintln!("[orchestra] {msg} ({done}/{total} done)");
        }
    }

    pub(crate) fn start_branch(&self, id: &str, round: usize) {
        let note = running_label(self.zh).to_string();
        self.update(id, BranchState::Running { round, note }, None);
    }

    pub(crate) fn set_round(&self, id: &str, round: usize) {
        let note = running_label(self.zh).to_string();
        self.update(id, BranchState::Running { round, note }, None);
    }

    pub(crate) fn set_waking(&self, id: &str, round: usize, who: &[String]) {
        let note = format_waking(who, self.zh);
        self.update(id, BranchState::Running { round, note }, None);
    }

    pub(crate) fn set_done(&self, id: &str, round: usize) {
        self.update(
            id,
            BranchState::Done { round },
            Some(format!("{id} · done R{round}")),
        );
    }

    pub(crate) fn set_paused(&self, id: &str, round: usize) {
        self.update(
            id,
            BranchState::Paused { round },
            Some(format!("{id} · paused R{round}")),
        );
    }

    pub(crate) fn freeze(&self) {
        let mut inner = self.inner.lock().unwrap();
        if inner.frozen {
            return;
        }
        if inner.is_tty && !inner.order.is_empty() {
            redraw_tty(&mut inner, self.zh);
            if inner.rendered_lines > 0 {
                let mut err = std::io::stderr().lock();
                let _ = writeln!(err);
                let _ = err.flush();
            }
        }
        inner.frozen = true;
    }
}

fn count_done(inner: &BoardInner) -> (usize, usize) {
    let done = inner
        .states
        .values()
        .filter(|s| matches!(s, BranchState::Done { .. }))
        .count();
    (done, inner.order.len())
}

fn running_label(zh: bool) -> &'static str {
    if zh { "运行中" } else { "running" }
}

fn format_waking(who: &[String], zh: bool) -> String {
    if who.is_empty() {
        return running_label(zh).to_string();
    }
    let sep = if zh { "、" } else { ", " };
    let head: Vec<&str> = who.iter().take(2).map(String::as_str).collect();
    let prefix = if zh { "等待 " } else { "wake " };
    if who.len() > 2 {
        format!("{prefix}{} (+{})", head.join(sep), who.len() - 2)
    } else {
        format!("{prefix}{}", head.join(sep))
    }
}

fn format_branch_line(id: &str, state: &BranchState, zh: bool) -> String {
    match state {
        BranchState::Queued => {
            let label = if zh { "排队中" } else { "queued" };
            format!("  [{id}] {label}")
        }
        BranchState::Running { round, note } => {
            format!("  [{id}] R{round:<4} · {note}")
        }
        BranchState::Done { round } => {
            let label = if zh { "完成" } else { "done" };
            format!("  [{id}] {label:<6} · R{round}")
        }
        BranchState::Paused { round } => {
            let label = if zh { "暂停" } else { "paused" };
            format!("  [{id}] {label:<6} · R{round}")
        }
    }
}

fn redraw_tty(inner: &mut BoardInner, zh: bool) {
    let (max_cols, max_rows) = term_bounds();
    let lines = build_lines(inner, zh, max_rows);
    let mut err = std::io::stderr().lock();
    if inner.rendered_lines > 1 {
        let _ = write!(err, "\x1b[{}A", inner.rendered_lines - 1);
    }
    // Disable auto-wrap during redraw so CJK/emoji width differences never drift cursor math.
    let _ = write!(err, "\x1b[?7l");
    for (i, line) in lines.iter().enumerate() {
        let clipped = clip_width(line, max_cols);
        if i + 1 < lines.len() {
            let _ = write!(err, "\r{clipped}\x1b[K\n");
        } else {
            let _ = write!(err, "\r{clipped}\x1b[K");
        }
    }
    // Clear any leftover rows below when the board shrinks, then restore auto-wrap.
    let _ = write!(err, "\x1b[J\x1b[?7h");
    let _ = err.flush();
    inner.rendered_lines = lines.len();
}

// Safe single-row width and visible-row budget so lines never wrap or scroll off the top and drift `\x1b[nA`.
fn term_bounds() -> (Option<usize>, Option<usize>) {
    match ratatui::crossterm::terminal::size() {
        Ok((cols, rows)) => (
            (cols > 1).then(|| usize::from(cols - 1)),
            (rows > 1).then(|| usize::from(rows - 1)),
        ),
        Err(_) => (None, None),
    }
}

// Truncate `s` to fit within `max` terminal display columns.
fn clip_width(s: &str, max: Option<usize>) -> String {
    let Some(limit) = max else {
        return s.to_string();
    };
    let mut used = 0usize;
    let mut out = String::new();
    for ch in s.chars() {
        if matches!(ch, '\n' | '\r') {
            continue;
        }
        let w = ch.width().unwrap_or(0);
        if used + w > limit {
            if limit >= 1 && used + 1 <= limit {
                out.push('…');
            }
            break;
        }
        used += w;
        out.push(ch);
    }
    out
}

fn build_lines(inner: &BoardInner, zh: bool, max_rows: Option<usize>) -> Vec<String> {
    let full_cap = max_rows.map_or(MAX_FULL_ROWS, |r| MAX_FULL_ROWS.min(r));
    if inner.order.len() <= full_cap {
        return inner
            .order
            .iter()
            .map(|id| {
                let st = inner.states.get(id).unwrap_or(&BranchState::Queued);
                format_branch_line(id, st, zh)
            })
            .collect();
    }

    let (done, total) = count_done(inner);
    let active = inner
        .states
        .values()
        .filter(|s| matches!(s, BranchState::Running { .. }))
        .count();
    let paused = inner
        .states
        .values()
        .filter(|s| matches!(s, BranchState::Paused { .. }))
        .count();
    let header = if zh {
        format!("[orchestra] 进度 {done}/{total} · 运行中 {active} · 暂停 {paused}")
    } else {
        format!("[orchestra] progress {done}/{total} · active {active} · paused {paused}")
    };
    let mut lines = vec![header];
    let active_cap = max_rows.map_or(MAX_ACTIVE_ROWS, |r| {
        MAX_ACTIVE_ROWS.min(r.saturating_sub(1))
    });
    for id in &inner.order {
        if lines.len() >= active_cap + 1 {
            break;
        }
        if let Some(st @ (BranchState::Running { .. } | BranchState::Paused { .. })) =
            inner.states.get(id)
        {
            lines.push(format_branch_line(id, st, zh));
        }
    }
    lines
}

// Print current branch progress, cost spent so far, and the `--resume` command on Ctrl+C.
pub(crate) fn print_interrupt_summary(
    endpoint: &Endpoint,
    spec_path: &Path,
    out_dir: &Path,
    exp: &Experiment,
    lang: &str,
) {
    let zh = lang == "zh";
    let total = exp.branches.len();
    let mut done_count = 0usize;
    let mut active_notes = Vec::new();
    let mut pending_count = 0usize;

    for b in &exp.branches {
        match Checkpoint::load(&out_dir.join(&b.branch_id)) {
            Ok(Some(cp)) if cp.done => done_count += 1,
            Ok(Some(cp)) => active_notes.push(format!("{}: R{}", b.branch_id, cp.round)),
            _ => pending_count += 1,
        }
    }

    {
        let mut err = std::io::stderr().lock();
        let _ = writeln!(
            err,
            "\n{}",
            if zh {
                "[orchestra] 收到中断信号（Ctrl+C），已停止推演。"
            } else {
                "[orchestra] interrupted (Ctrl+C), run stopped."
            }
        );
        if zh {
            let _ = write!(
                err,
                "[orchestra] 当前进度：已完成 {done_count}/{total} 分支"
            );
            if !active_notes.is_empty() {
                let _ = write!(err, " · 进行中：{}", active_notes.join(", "));
            }
            if pending_count > 0 {
                let _ = write!(err, " · 未开始：{pending_count}");
            }
            let _ = writeln!(err);
        } else {
            let _ = write!(
                err,
                "[orchestra] progress: {done_count}/{total} branches done"
            );
            if !active_notes.is_empty() {
                let _ = write!(err, " · in progress: {}", active_notes.join(", "));
            }
            if pending_count > 0 {
                let _ = write!(err, " · pending: {pending_count}");
            }
            let _ = writeln!(err);
        }
    }

    let _ = super::print_bill(endpoint, out_dir, exp, lang);

    if done_count < total {
        if zh {
            eprintln!(
                "[orchestra] 续跑命令：mypi conduct {} --resume {}",
                spec_path.display(),
                out_dir.display()
            );
        } else {
            eprintln!(
                "[orchestra] resume with: mypi conduct {} --resume {}",
                spec_path.display(),
                out_dir.display()
            );
        }
    }
}
