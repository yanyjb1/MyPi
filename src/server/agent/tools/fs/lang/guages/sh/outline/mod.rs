// The shell's structure: the read of a text and the line table built on it.

use std::path::Path;

use crate::server::agent::tools::fs::lang::{Line, Table};

mod scan;
mod sort;

pub(super) use scan::{Code, Lit, Read, read};

// The suffixes this sorter answers to: a POSIX script, and the two shells whose structure it reads alike.
pub(crate) const SUFFIXES: &[&str] = &["sh", "bash", "zsh"];

// The dialect a text asks for: the interpreter its own first line names, and POSIX where a script claims none. A suffix names no dialect, since most `.sh` files are bash in fact.
pub(super) fn dialect(text: &str) -> Dialect {
    let head = text.lines().next().unwrap_or("").trim_start();
    let Some(rest) = head.strip_prefix("#!") else {
        return Dialect::Sh;
    };
    match interpreter(rest.split_whitespace()) {
        "bash" => Dialect::Bash,
        "zsh" => Dialect::Zsh,
        _ => Dialect::Sh,
    }
}

// The interpreter a shebang names: its first word that is no flag, with `env` and the flags it carries stepped over.
fn interpreter<'a>(words: impl Iterator<Item = &'a str>) -> &'a str {
    let mut behind = false;
    for word in words.filter(|word| !word.starts_with('-')) {
        let name = word.rsplit('/').next().unwrap_or(word);
        if behind || name != "env" {
            return name;
        }
        behind = true;
    }
    ""
}

// The three dialects a shell text may ask for. They are no chain of supersets: each reads most of the others' scripts, and none of them reads all.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Dialect {
    Sh,
    Bash,
    Zsh,
}

impl Dialect {
    // The program that reads this dialect.
    pub(super) fn interpreter(self) -> &'static str {
        match self {
            Dialect::Sh => "sh",
            Dialect::Bash => "bash",
            Dialect::Zsh => "zsh",
        }
    }

    // The dialect's own name under shfmt.
    pub(super) fn shfmt(self) -> &'static str {
        match self {
            Dialect::Sh => "posix",
            Dialect::Bash => "bash",
            Dialect::Zsh => "zsh",
        }
    }

    // The dialect's own name under shellcheck; `None` for the one it has no dialect for.
    pub(super) fn shellcheck(self) -> Option<&'static str> {
        match self {
            Dialect::Sh => Some("sh"),
            Dialect::Bash => Some("bash"),
            Dialect::Zsh => None,
        }
    }
}

// One file's line table.
pub(crate) fn table(_path: &Path, text: &str) -> Table {
    let raw: Vec<&str> = text.lines().collect();
    let read = read(text);
    let blocks = sort::blocks(&read.code);
    let mut table = Table::new(raw.len(), &super::LANGUAGE);
    sort::pieces(&raw, &read.code, &blocks, &mut table);
    sort::hats(&raw, &read, &mut table);
    sort::control(&blocks, &mut table);
    table
}

// The kind of piece a line opens: a function, in this language's own word for it.
pub(crate) fn shape(line: &Line) -> Option<&str> {
    let label = line.label.as_deref()?;
    label.split_whitespace().find(|word| *word == "fn")
}

// The name a piece binds, read back from the label `shape` was handed.
pub(super) fn named(line: &Line) -> Option<&str> {
    let label = line.label.as_deref()?;
    let name = label.rsplit_once(' ')?.0;
    (!name.is_empty()).then_some(name)
}
