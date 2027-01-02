// Shell file suffixes and shebang/extension dialect detection (`sh`, `bash`, `zsh`).

use std::path::Path;

// The suffixes this sorter answers to: a POSIX script, and the two shells whose structure it reads alike.
pub(crate) const SUFFIXES: &[&str] = &["sh", "ash", "dash", "bash", "zsh"];

// The dialect a text asks for: the interpreter its own first line names, falling back to its suffix (`.bash`/`.zsh`) and finally POSIX `sh`.
pub(crate) fn dialect(path: &Path, text: &str) -> Dialect {
    let head = text.lines().next().unwrap_or("").trim_start();
    if let Some(rest) = head.strip_prefix("#!") {
        return match interpreter(rest.split_whitespace()) {
            "bash" => Dialect::Bash,
            "zsh" => Dialect::Zsh,
            _ => Dialect::Sh,
        };
    }
    match path.extension().and_then(|e| e.to_str()) {
        Some(ext) if ext.eq_ignore_ascii_case("bash") => Dialect::Bash,
        Some(ext) if ext.eq_ignore_ascii_case("zsh") => Dialect::Zsh,
        _ => Dialect::Sh,
    }
}

// The interpreter a shebang names: its first word that is no flag, stepping over `env` and its flags.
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

// The three dialects a shell text may ask for.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Dialect {
    Sh,
    Bash,
    Zsh,
}

impl Dialect {
    // The program that reads this dialect.
    pub(crate) fn interpreter(self) -> &'static str {
        match self {
            Dialect::Sh => "sh",
            Dialect::Bash => "bash",
            Dialect::Zsh => "zsh",
        }
    }

    // The dialect's own name under shfmt.
    pub(crate) fn shfmt(self) -> &'static str {
        match self {
            Dialect::Sh => "posix",
            Dialect::Bash => "bash",
            Dialect::Zsh => "zsh",
        }
    }

    // The dialect's own name under shellcheck; `None` for the one it has no dialect for.
    pub(crate) fn shellcheck(self) -> Option<&'static str> {
        match self {
            Dialect::Sh => Some("sh"),
            Dialect::Bash => Some("bash"),
            Dialect::Zsh => None,
        }
    }
}
