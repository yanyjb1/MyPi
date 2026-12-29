// The protected-name table: files no agent tool may read, change, or surface. One compiled `secrets.yaml`, parsed once.

use std::path::Path;
use std::sync::LazyLock;

use serde::Deserialize;

// The compiled-in table; its names, suffixes and exemptions are the whole of what a protected file is.
const TABLE: &str = include_str!("secrets.yaml");

// How strongly a shell token naming a protected file is judged: fixed high-confidence names block outright, ambiguous suffixes ask first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Level {
    Block,
    Warn,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rules {
    names: Vec<String>,
    suffixes: Vec<String>,
    allow: Vec<String>,
}

static RULES: LazyLock<Rules> = LazyLock::new(|| {
    let file: Rules = serde_yaml::from_str(TABLE).expect("the compiled-in protected names parse");
    Rules {
        names: file
            .names
            .into_iter()
            .map(|name| name.to_ascii_lowercase())
            .collect(),
        suffixes: file
            .suffixes
            .into_iter()
            .map(|name| name.to_ascii_lowercase())
            .collect(),
        allow: file
            .allow
            .into_iter()
            .map(|name| name.to_ascii_lowercase())
            .collect(),
    }
});

// Whether a path names a protected file, judged by its final name alone: any directory, any path form, one answer.
pub(crate) fn hidden(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| classify_name(&name.to_ascii_lowercase()).is_some())
}

// Whether a shell word carries a protected name anywhere inside it, and how strongly to judge it (`open('models.yml')`, `--config=/x/models.yml`, `cert.pem`).
pub(crate) fn classify_word(word: &str) -> Option<Level> {
    let mut warn = false;
    for run in runs(word) {
        match classify_name(&basename(&run).to_ascii_lowercase()) {
            Some(Level::Block) => return Some(Level::Block),
            Some(Level::Warn) => warn = true,
            None => {}
        }
    }
    warn.then_some(Level::Warn)
}

// Judge one already-lower-case filename: exemptions win, then high-confidence names block, then protected suffixes warn.
fn classify_name(name: &str) -> Option<Level> {
    if RULES.allow.iter().any(|pattern| glob(pattern, name)) {
        return None;
    }
    if RULES.names.iter().any(|pattern| glob(pattern, name)) {
        return Some(Level::Block);
    }
    if RULES.suffixes.iter().any(|pattern| glob(pattern, name)) {
        return Some(Level::Warn);
    }
    None
}

// The maximal filename-shaped runs of one word: characters a name is spelled with, split on everything else.
fn runs(word: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    for ch in word.chars() {
        if is_name_char(ch) {
            current.push(ch);
        } else if !current.is_empty() {
            out.push(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}

// Characters a filename may be spelled with; anything else (`'`, `(`, `=`, space, ...) separates one run from the next.
fn is_name_char(ch: char) -> bool {
    ch.is_alphanumeric() || matches!(ch, '.' | '_' | '-' | '~' | '/' | '\\' | '*' | '?')
}

// The last path segment of one run.
fn basename(run: &str) -> &str {
    run.rsplit(['/', '\\']).next().unwrap_or(run)
}

// `*` matches any run of characters, `?` one character; the whole name must be covered.
fn glob(pattern: &str, text: &str) -> bool {
    let pat: Vec<char> = pattern.chars().collect();
    let body: Vec<char> = text.chars().collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let mut star: Option<(usize, usize)> = None;
    while ti < body.len() {
        if pi < pat.len() && (pat[pi] == '?' || pat[pi] == body[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < pat.len() && pat[pi] == '*' {
            star = Some((pi, ti));
            pi += 1;
        } else if let Some((sp, st)) = star {
            pi = sp + 1;
            ti = st + 1;
            star = Some((sp, st + 1));
        } else {
            return false;
        }
    }
    while pi < pat.len() && pat[pi] == '*' {
        pi += 1;
    }
    pi == pat.len()
}
