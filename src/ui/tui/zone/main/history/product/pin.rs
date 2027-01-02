// The pin: the ESC row laid under the last segment, with a six-column accent shimmer band.

use std::time::Duration;

use ratatui::style::Modifier;

use super::super::row::{Ink, Lead, Row, Run};
use crate::ui::tui::text::glyphs as g;
use crate::ui::tui::text::{char_width, duration};
use crate::ui::tui::theme::fixed;

// Columns the sweep walks per second, whatever the stream does.
const SWEEP_CELLS_PER_SEC: u128 = 30;
// Columns the shimmer band takes.
const BAND: usize = 6;

// `spinner ESC <elapsed> · <label>`; thinking sweeps the label, a call sweeps `ESC`.
pub(crate) fn esc_row(spinner: char, elapsed: Duration, label: &str, thinking: bool) -> Row {
    let millis = elapsed.as_millis();
    let phase = (millis * SWEEP_CELLS_PER_SEC / 1000) as usize;
    let mut runs = vec![
        Run::fixed(spinner.to_string(), fixed::DIM),
        Run::fixed(" ".to_string(), fixed::DIM),
    ];
    if thinking {
        runs.push(Run::accent(g::ESC));
    } else {
        runs.extend(sweep_runs(g::ESC, phase));
    }
    runs.push(Run::fixed(
        format!(" {} ", duration(millis as u64)),
        fixed::DIM,
    ));
    let label = label.trim();
    if !label.is_empty() {
        runs.push(Run::fixed(format!(" {} ", g::SEP), fixed::DIM));
        if thinking {
            runs.extend(sweep_runs(label, phase));
        } else {
            runs.push(Run::accent(label));
        }
    }
    Row::of(Lead::None, runs)
}

// The label split into runs, shaded by how close each column sits to the band's heart.
fn sweep_runs(text: &str, phase: usize) -> Vec<Run> {
    let total = text.chars().map(char_width).sum::<usize>() + BAND;
    let mut groups: Vec<(Ink, String)> = Vec::new();
    let mut column = 0usize;
    for ch in text.chars() {
        let ink = ink_at((phase + column) % total);
        column += char_width(ch);
        match groups.last_mut() {
            Some((last, buffer)) if *last == ink => buffer.push(ch),
            _ => groups.push((ink, ch.to_string())),
        }
    }
    groups
        .into_iter()
        .map(|(ink, text)| Run::with(text, Some(ink), Modifier::empty()))
        .collect()
}

// The band's heart is the plain accent, each side one step toward the card fill.
fn ink_at(position: usize) -> Ink {
    match position {
        2 | 3 => Ink::Accent,
        1 | 4 => Ink::AccentShade(1),
        _ => Ink::AccentShade(2),
    }
}
