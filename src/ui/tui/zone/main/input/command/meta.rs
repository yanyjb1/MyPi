// Command vocabulary: metadata, call/return contract, word scanning and table validation.

use super::super::super::desk::{Effect, Hire};
use super::super::ctx::Data;
use super::super::{ExitRequest, Notice};
use crate::ui::tui::zone::Frame;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arg {
    Path,
    Model,
    Profile,
    Effort,
    Skill,
    Number,
    Text,
}

#[derive(Debug, Clone, Copy)]
pub struct CommandMeta {
    pub name: &'static str,
    pub aliases: &'static [&'static str],
    pub args: &'static [Arg],
    pub detail: &'static str,
    pub run: fn(&mut Call<'_>) -> Done,
}

impl CommandMeta {
    pub fn arg(&self, level: usize) -> Option<Arg> {
        self.args.get(level).copied()
    }
}

pub struct Call<'a> {
    pub args: &'a str,
    pub session: Option<i64>,
    pub data: &'a mut Data,
}

pub struct Write {
    pub letter: Frame,
    pub effect: Option<Effect>,
    pub notice: Notice,
}

impl Write {
    pub fn new(letter: Frame, notice: Notice) -> Write {
        Write {
            letter,
            effect: None,
            notice,
        }
    }
}

pub enum Done {
    Write(Write),
    Submit {
        prefix: Option<String>,
        skill: Option<String>,
        text: String,
        prepare: bool,
    },
    Exit(ExitRequest),
    Hire(Hire),
    Notice(Notice),
    Hold,
}

pub fn lookup<'a>(table: &'a [CommandMeta], name: &str) -> Option<&'a CommandMeta> {
    table
        .iter()
        .find(|c| c.name == name || c.aliases.contains(&name))
}

pub fn word(line: &str, cursor: usize) -> (usize, String) {
    let chars: Vec<char> = line.chars().collect();
    let cursor = cursor.min(chars.len());
    let mut start = cursor;
    while start > 0 && !chars[start - 1].is_whitespace() {
        start -= 1;
    }
    (start, chars[start..cursor].iter().collect())
}

pub fn word_index(before: &str) -> usize {
    let words = before.split_whitespace().count();
    if before.chars().last().is_some_and(char::is_whitespace) {
        words
    } else {
        words.saturating_sub(1)
    }
}

pub fn path_shaped(word: &str) -> bool {
    word.contains('/') && word != "/"
}

pub fn split<'t, 'i>(
    table: &'t [CommandMeta],
    input: &'i str,
) -> Option<(&'t CommandMeta, &'i str)> {
    let input = input.trim();
    if !input.starts_with('/') || input.len() == 1 {
        return None;
    }
    let (head, args) = match input.split_once(char::is_whitespace) {
        Some((head, args)) => (head, args.trim()),
        None => (input, ""),
    };
    lookup(table, head).map(|c| (c, args))
}

pub const fn valid(table: &[CommandMeta]) -> bool {
    let mut i = 0;
    while i < table.len() {
        let c = table[i];
        if !slash(c.name) || c.detail.is_empty() {
            return false;
        }
        let mut k = 0;
        while k + 1 < c.args.len() {
            if matches!(c.args[k], Arg::Text) {
                return false;
            }
            k += 1;
        }
        let mut j = 0;
        while j < c.aliases.len() {
            if !slash(c.aliases[j]) {
                return false;
            }
            let mut m = 0;
            while m < table.len() {
                if eq(c.aliases[j], table[m].name) {
                    return false;
                }
                let mut n = 0;
                while n < table[m].aliases.len() {
                    if (m < i || (m == i && n < j)) && eq(c.aliases[j], table[m].aliases[n]) {
                        return false;
                    }
                    n += 1;
                }
                m += 1;
            }
            j += 1;
        }
        let mut m = 0;
        while m < i {
            if eq(c.name, table[m].name) {
                return false;
            }
            m += 1;
        }
        i += 1;
    }
    true
}

const fn slash(name: &str) -> bool {
    !name.is_empty() && name.as_bytes()[0] == b'/'
}

const fn eq(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}
