// POSIX shell atomic command splitter: quotes, escapes, comments, heredocs and recursive command substitutions.

use super::types::{Atom, MAX_DEPTH, take_balanced_paren};

// Leading shell keywords that introduce a new command in statement position.
const LEAD_KEYWORDS: &[&str] = &[
    "if", "then", "elif", "else", "do", "while", "until", "time", "coproc", "!",
];

// Standalone control keywords or loop headers that carry no command of their own.
const DROP_KEYWORDS: &[&str] = &["fi", "done", "esac", "in", "for", "case"];

// Parse POSIX shell text into flat atoms, recursively extracting `$(...)`, `<(...)`, `>(...)`, `` `...` ``, `-c`, and `eval`.
pub(super) fn parse(src: &str, depth: u8, out: &mut Vec<Atom>) {
    if depth >= MAX_DEPTH {
        return;
    }
    let start_len = out.len();
    let mut subs: Vec<String> = Vec::new();
    let bytes = src.as_bytes();
    let mut i = 0usize;
    let mut cur_words: Vec<String> = Vec::new();
    let mut cur_redirs: Vec<String> = Vec::new();
    let mut word = String::new();
    let mut in_word = false;
    let mut expect_redir: Option<bool> = None;
    let mut piped_in = false;
    let mut has_heredoc = false;
    let mut pending_heredocs: Vec<(String, bool)> = Vec::new();

    let flush_word = |word: &mut String,
                      in_word: &mut bool,
                      cur_words: &mut Vec<String>,
                      cur_redirs: &mut Vec<String>,
                      expect_redir: &mut Option<bool>| {
        if !*in_word {
            return;
        }
        let taken = std::mem::take(word);
        *in_word = false;
        if let Some(is_out) = expect_redir.take() {
            if is_out {
                cur_redirs.push(taken);
            }
            return;
        }
        cur_words.push(taken);
    };

    let flush_atom = |cur_words: &mut Vec<String>,
                      cur_redirs: &mut Vec<String>,
                      piped_in: &mut bool,
                      piped_out: bool,
                      has_heredoc: &mut bool,
                      out: &mut Vec<Atom>| {
        strip_leads(cur_words);
        let heredoc = std::mem::take(has_heredoc);
        if !cur_words.is_empty() || !cur_redirs.is_empty() || heredoc {
            out.push(Atom {
                words: std::mem::take(cur_words),
                redirects: std::mem::take(cur_redirs),
                piped_in: *piped_in,
                piped_out,
                has_heredoc: heredoc,
            });
        }
        *piped_in = piped_out;
    };

    while i < bytes.len() {
        let rest = &src[i..];

        // Treat unquoted `${IFS}` and `$IFS` as whitespace separators to defeat spacing obfuscation.
        if let Some(len) = ifs_prefix(rest) {
            flush_word(
                &mut word,
                &mut in_word,
                &mut cur_words,
                &mut cur_redirs,
                &mut expect_redir,
            );
            i += len;
            continue;
        }

        let Some(ch) = rest.chars().next() else {
            break;
        };

        match ch {
            '#' if !in_word => {
                while i < bytes.len() && bytes[i] != b'\n' {
                    i += 1;
                }
            }
            '\'' => {
                in_word = true;
                i += 1;
                while i < bytes.len() && bytes[i] != b'\'' {
                    let c = src[i..].chars().next().unwrap();
                    word.push(c);
                    i += c.len_utf8();
                }
                if i < bytes.len() {
                    i += 1;
                }
            }
            '"' => {
                in_word = true;
                i += 1;
                while i < bytes.len() {
                    let c = src[i..].chars().next().unwrap();
                    if c == '"' {
                        i += 1;
                        break;
                    }
                    if c == '\\' && i + 1 < bytes.len() {
                        let next = src[i + 1..].chars().next().unwrap();
                        if matches!(next, '"' | '\\' | '$' | '`' | '\n') {
                            if next != '\n' {
                                word.push(next);
                            }
                            i += 1 + next.len_utf8();
                            continue;
                        }
                    }
                    if c == '$' && src[i + 1..].starts_with('(') {
                        let (body, end) = take_balanced_paren(src, i + 1);
                        subs.push(body);
                        word.push_str(&src[i..end]);
                        i = end;
                        continue;
                    }
                    if c == '`' {
                        let (body, end) = take_backtick(src, i);
                        subs.push(body);
                        word.push_str(&src[i..end]);
                        i = end;
                        continue;
                    }
                    word.push(c);
                    i += c.len_utf8();
                }
            }
            '\\' => {
                i += 1;
                if i < bytes.len() {
                    let next = src[i..].chars().next().unwrap();
                    if next == '\n' {
                        i += 1;
                    } else if next == '\r' && i + 1 < bytes.len() && bytes[i + 1] == b'\n' {
                        i += 2;
                    } else {
                        in_word = true;
                        word.push(next);
                        i += next.len_utf8();
                    }
                }
            }
            '$' if rest.starts_with("$(") => {
                in_word = true;
                let (body, end) = take_balanced_paren(src, i + 1);
                subs.push(body);
                word.push_str(&src[i..end]);
                i = end;
            }
            '$' if rest.starts_with("$'") => {
                in_word = true;
                i += 2;
                while i < bytes.len() {
                    let c = src[i..].chars().next().unwrap();
                    if c == '\'' {
                        i += 1;
                        break;
                    }
                    if c == '\\' && i + 1 < bytes.len() {
                        let next = src[i + 1..].chars().next().unwrap();
                        word.push(next);
                        i += 1 + next.len_utf8();
                        continue;
                    }
                    word.push(c);
                    i += c.len_utf8();
                }
            }
            '`' => {
                in_word = true;
                let (body, end) = take_backtick(src, i);
                subs.push(body);
                word.push_str(&src[i..end]);
                i = end;
            }
            '<' | '>' if rest.as_bytes().get(1) == Some(&b'(') => {
                in_word = true;
                let (body, end) = take_balanced_paren(src, i + 1);
                subs.push(body);
                word.push_str(&src[i..end]);
                i = end;
            }
            '<' if rest.starts_with("<<<") => {
                flush_word(
                    &mut word,
                    &mut in_word,
                    &mut cur_words,
                    &mut cur_redirs,
                    &mut expect_redir,
                );
                expect_redir = Some(false);
                i += 3;
            }
            '<' if rest.starts_with("<<") => {
                flush_word(
                    &mut word,
                    &mut in_word,
                    &mut cur_words,
                    &mut cur_redirs,
                    &mut expect_redir,
                );
                i += 2;
                if i < bytes.len() && bytes[i] == b'-' {
                    i += 1;
                }
                while i < bytes.len() && matches!(bytes[i], b' ' | b'\t') {
                    i += 1;
                }
                let (delim, quoted, end) = take_heredoc_delim(src, i);
                if !delim.is_empty() {
                    has_heredoc = true;
                    pending_heredocs.push((delim, quoted));
                }
                i = end;
            }
            '>' => {
                if in_word && !word.is_empty() && word.chars().all(|c| c.is_ascii_digit()) {
                    word.clear();
                    in_word = false;
                } else {
                    flush_word(
                        &mut word,
                        &mut in_word,
                        &mut cur_words,
                        &mut cur_redirs,
                        &mut expect_redir,
                    );
                }
                i += 1;
                if i < bytes.len() && matches!(bytes[i], b'>' | b'|') {
                    i += 1;
                } else if i < bytes.len() && bytes[i] == b'&' {
                    i += 1;
                    expect_redir = Some(false);
                    continue;
                }
                expect_redir = Some(true);
            }
            '<' => {
                flush_word(
                    &mut word,
                    &mut in_word,
                    &mut cur_words,
                    &mut cur_redirs,
                    &mut expect_redir,
                );
                i += 1;
                if i < bytes.len() && bytes[i] == b'&' {
                    i += 1;
                }
                expect_redir = Some(false);
            }
            '|' => {
                flush_word(
                    &mut word,
                    &mut in_word,
                    &mut cur_words,
                    &mut cur_redirs,
                    &mut expect_redir,
                );
                if rest.starts_with("||") {
                    flush_atom(
                        &mut cur_words,
                        &mut cur_redirs,
                        &mut piped_in,
                        false,
                        &mut has_heredoc,
                        out,
                    );
                    i += 2;
                } else {
                    flush_atom(
                        &mut cur_words,
                        &mut cur_redirs,
                        &mut piped_in,
                        true,
                        &mut has_heredoc,
                        out,
                    );
                    i += if rest.starts_with("|&") { 2 } else { 1 };
                }
            }
            '&' => {
                flush_word(
                    &mut word,
                    &mut in_word,
                    &mut cur_words,
                    &mut cur_redirs,
                    &mut expect_redir,
                );
                if rest.starts_with("&>>") {
                    expect_redir = Some(true);
                    i += 3;
                } else if rest.starts_with("&>") {
                    expect_redir = Some(true);
                    i += 2;
                } else {
                    flush_atom(
                        &mut cur_words,
                        &mut cur_redirs,
                        &mut piped_in,
                        false,
                        &mut has_heredoc,
                        out,
                    );
                    i += if rest.starts_with("&&") { 2 } else { 1 };
                }
            }
            ';' | '(' | ')' | '{' | '}' => {
                flush_word(
                    &mut word,
                    &mut in_word,
                    &mut cur_words,
                    &mut cur_redirs,
                    &mut expect_redir,
                );
                flush_atom(
                    &mut cur_words,
                    &mut cur_redirs,
                    &mut piped_in,
                    false,
                    &mut has_heredoc,
                    out,
                );
                i += 1;
            }
            '\n' | '\r' => {
                flush_word(
                    &mut word,
                    &mut in_word,
                    &mut cur_words,
                    &mut cur_redirs,
                    &mut expect_redir,
                );
                flush_atom(
                    &mut cur_words,
                    &mut cur_redirs,
                    &mut piped_in,
                    false,
                    &mut has_heredoc,
                    out,
                );
                i += if ch == '\r' && i + 1 < bytes.len() && bytes[i + 1] == b'\n' {
                    2
                } else {
                    1
                };
                if !pending_heredocs.is_empty() {
                    let queued = std::mem::take(&mut pending_heredocs);
                    for (delim, quoted) in queued {
                        i = skip_heredoc_body(src, i, &delim, quoted, &mut subs);
                    }
                }
            }
            c if c.is_whitespace() => {
                flush_word(
                    &mut word,
                    &mut in_word,
                    &mut cur_words,
                    &mut cur_redirs,
                    &mut expect_redir,
                );
                i += c.len_utf8();
            }
            c => {
                in_word = true;
                word.push(c);
                i += c.len_utf8();
            }
        }
    }

    flush_word(
        &mut word,
        &mut in_word,
        &mut cur_words,
        &mut cur_redirs,
        &mut expect_redir,
    );
    flush_atom(
        &mut cur_words,
        &mut cur_redirs,
        &mut piped_in,
        false,
        &mut has_heredoc,
        out,
    );

    // Unpack inline shell strings from `sh/bash/zsh -c "..."` and `eval "..."`.
    for atom in &out[start_len..] {
        collect_inline_shell(&atom.words, &mut subs);
    }

    for sub in subs {
        parse(&sub, depth + 1, out);
    }
}

// Extract nested command text passed to `sh/bash/zsh/dash -c "..."` or `eval ...`.
fn collect_inline_shell(words: &[String], subs: &mut Vec<String>) {
    let mut i = 0usize;
    while i < words.len() {
        let base = words[i].rsplit('/').next().unwrap_or(&words[i]);
        if matches!(
            base,
            "sudo" | "doas" | "pkexec" | "env" | "nohup" | "command" | "exec" | "time" | "nice"
        ) || (words[i].contains('=') && !words[i].starts_with('-'))
        {
            i += 1;
            continue;
        }
        if base == "eval" {
            let rest = words[i + 1..]
                .iter()
                .skip_while(|w| w.as_str() == "--")
                .cloned()
                .collect::<Vec<_>>()
                .join(" ");
            if !rest.trim().is_empty() {
                subs.push(rest);
            }
            return;
        }
        if matches!(base, "sh" | "bash" | "zsh" | "dash") {
            let mut j = i + 1;
            while j < words.len() {
                let arg = words[j].as_str();
                if arg == "--" {
                    break;
                }
                if arg == "-c"
                    || (arg.starts_with('-') && !arg.starts_with("--") && arg[1..].contains('c'))
                {
                    if let Some(script) = words.get(j + 1)
                        && !script.trim().is_empty()
                    {
                        subs.push(script.clone());
                    }
                    return;
                }
                if !arg.starts_with('-') {
                    break;
                }
                j += 1;
            }
        }
        return;
    }
}

// Strip leading POSIX control keywords and `VAR=val` env assignments so the real command sits first.
fn strip_leads(words: &mut Vec<String>) {
    while let Some(first) = words.first() {
        if LEAD_KEYWORDS.contains(&first.as_str()) {
            words.remove(0);
            continue;
        }
        if DROP_KEYWORDS.contains(&first.as_str()) {
            words.clear();
            return;
        }
        if is_env_assignment(first) && words.len() > 1 {
            words.remove(0);
            continue;
        }
        break;
    }
}

fn is_env_assignment(word: &str) -> bool {
    let Some((name, _)) = word.split_once('=') else {
        return false;
    };
    !name.is_empty()
        && name
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn ifs_prefix(rest: &str) -> Option<usize> {
    for form in ["${IFS}", "$IFS"] {
        if rest.len() >= form.len() && rest[..form.len()].eq_ignore_ascii_case(form) {
            return Some(form.len());
        }
    }
    None
}

// Extract `` `...` `` starting at `open` (which points to `` ` ``).
fn take_backtick(src: &str, open: usize) -> (String, usize) {
    let bytes = src.as_bytes();
    let mut i = open + 1;
    let mut body = String::new();
    while i < bytes.len() {
        let c = src[i..].chars().next().unwrap();
        if c == '`' {
            return (body, i + 1);
        }
        if c == '\\' && i + 1 < bytes.len() {
            let next = src[i + 1..].chars().next().unwrap();
            if matches!(next, '`' | '\\' | '$') {
                body.push(next);
                i += 1 + next.len_utf8();
                continue;
            }
        }
        body.push(c);
        i += c.len_utf8();
    }
    (body, i)
}

// Read the heredoc delimiter token after `<<` / `<<-`, reporting whether it was quoted.
fn take_heredoc_delim(src: &str, start: usize) -> (String, bool, usize) {
    let bytes = src.as_bytes();
    let mut i = start;
    let mut delim = String::new();
    let mut quoted = false;
    while i < bytes.len() {
        let c = src[i..].chars().next().unwrap();
        if c.is_whitespace() || matches!(c, ';' | '|' | '&' | '(' | ')' | '<' | '>') {
            break;
        }
        if c == '\'' || c == '"' {
            quoted = true;
            let q = c;
            i += 1;
            while i < bytes.len() {
                let d = src[i..].chars().next().unwrap();
                i += d.len_utf8();
                if d == q {
                    break;
                }
                delim.push(d);
            }
            continue;
        }
        if c == '\\' && i + 1 < bytes.len() {
            quoted = true;
            let next = src[i + 1..].chars().next().unwrap();
            delim.push(next);
            i += 1 + next.len_utf8();
            continue;
        }
        delim.push(c);
        i += c.len_utf8();
    }
    (delim, quoted, i)
}

// Advance past a POSIX heredoc body, extracting `$(...)` when the delimiter was unquoted.
fn skip_heredoc_body(
    src: &str,
    start: usize,
    delim: &str,
    quoted: bool,
    subs: &mut Vec<String>,
) -> usize {
    let bytes = src.as_bytes();
    let mut i = start;
    while i < bytes.len() {
        let line_start = i;
        while i < bytes.len() && bytes[i] != b'\n' {
            i += 1;
        }
        let line_end = if i > line_start && bytes[i - 1] == b'\r' {
            i - 1
        } else {
            i
        };
        let line = &src[line_start..line_end];
        if i < bytes.len() {
            i += 1;
        }
        if line.trim_start_matches('\t') == delim {
            return i;
        }
        if !quoted {
            extract_subs(line, subs);
        }
    }
    i
}

fn extract_subs(text: &str, subs: &mut Vec<String>) {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'$' && text[i + 1..].starts_with('(') {
            let (body, end) = take_balanced_paren(text, i + 1);
            subs.push(body);
            i = end;
        } else if bytes[i] == b'`' {
            let (body, end) = take_backtick(text, i);
            subs.push(body);
            i = end;
        } else {
            i += text[i..].chars().next().unwrap().len_utf8();
        }
    }
}
