//! Compaction: where to cut, what the summary request carries, and what may be kept.

use std::collections::BTreeMap;

use anyhow::{Result, bail};

use crate::server::agent::contract::message::Message;
use crate::server::agent::contract::types::{Borrow, Retention};

/// The cut: leading slice length (`&messages[..cut]`) to summarize, and the intervals that survive verbatim.
#[derive(Debug, Default)]
pub struct Plan {
    pub cut: usize,
    pub borrows: Vec<Borrow>,
}

/// Keep nothing: the whole history goes into the summary.
fn keeps_nothing(retention: Retention) -> bool {
    match retention {
        Retention::Chars(budget) => budget == 0,
        Retention::Blocks(want) => want == 0,
    }
}

/// Cut from the newest block backwards, whole blocks at a time, without copying messages.
/// The newest block always stays unless the budget is zero. The round writing the compaction
/// is not history yet, so its own blocks are never counted or kept.
pub fn plan(messages: &[Message], meta: &[(i64, i64)], retention: Retention, own: i64) -> Plan {
    debug_assert_eq!(messages.len(), meta.len());
    let len = messages.len().min(meta.len());
    let end = meta[..len]
        .iter()
        .rposition(|&(turn, _)| turn != own)
        .map_or(0, |at| at + 1);

    if keeps_nothing(retention) {
        return Plan {
            cut: end,
            borrows: Vec::new(),
        };
    }

    let mut kept_chars = 0usize;
    let mut kept_blocks = 0usize;
    let mut cut_at = None;
    for at in (0..end).rev() {
        let (turn, _) = meta[at];
        if turn == own {
            continue;
        }
        let weight = chars(&messages[at]);
        let fits = match retention {
            Retention::Chars(budget) => kept_blocks == 0 || kept_chars + weight <= budget,
            Retention::Blocks(want) => kept_blocks == 0 || kept_blocks < want,
        };
        if !fits {
            break;
        }
        kept_chars += weight;
        kept_blocks += 1;
        cut_at = Some(at);
    }

    let Some(cut) = cut_at else {
        return Plan::default();
    };

    let mut kept: BTreeMap<i64, Vec<i64>> = BTreeMap::new();
    for &(turn, block) in &meta[cut..end] {
        if turn != own {
            kept.entry(turn).or_default().push(block);
        }
    }

    // The intervals a turn keeps are the blocks it actually sends: a compaction round hands out
    // only its summary, so its instruction is never borrowed back.
    let borrows = kept
        .into_values()
        .map(|blocks| Borrow {
            ranges: runs(&blocks),
        })
        .collect();

    Plan { cut, borrows }
}

/// Ascending block ids as closed intervals: adjacent ids share one.
fn runs(blocks: &[i64]) -> Vec<[i64; 2]> {
    let mut out: Vec<[i64; 2]> = Vec::new();
    for block in blocks {
        match out.last_mut() {
            Some(last) if last[1] + 1 == *block => last[1] = *block,
            _ => out.push([*block, *block]),
        }
    }
    out
}

/// How many characters a string holds; the only unit this domain measures in.
fn width(text: &str) -> usize {
    text.chars().count()
}

/// What one message weighs, in characters. The estimate is the only size this domain has.
pub fn chars(message: &Message) -> usize {
    match message {
        Message::User {
            prefix,
            content,
            suffix,
        } => {
            prefix.as_deref().map_or(0, width) + width(content) + suffix.as_deref().map_or(0, width)
        }
        Message::Assistant { content } => width(content),
        Message::Reasoning { content } => width(content),
        Message::Call { name, args, .. } => width(name) + width(args) + 32,
        Message::Result { result, .. } => width(result),
    }
}

pub fn region_chars(region: &[Message]) -> usize {
    region.iter().map(chars).sum()
}

/// A summary that is not smaller than the region it replaces is a net loss.
pub fn check_shrink(summary: &str, region: &[Message]) -> Result<()> {
    let before = region_chars(region);
    let after = width(summary);
    if after >= before {
        bail!(
            "the summary is not smaller than the region it replaces ({after}/{before} characters); the context is untouched"
        );
    }
    Ok(())
}

/// Fold the focus into the instruction; a missing focus drops the marker's whole line.
pub fn render_instruction(template: &str, focus: &str) -> String {
    if focus.trim().is_empty() {
        return template
            .lines()
            .filter(|line| !line.contains("{{focus}}"))
            .collect::<Vec<_>>()
            .join("\n");
    }
    template.replace("{{focus}}", focus.trim())
}
