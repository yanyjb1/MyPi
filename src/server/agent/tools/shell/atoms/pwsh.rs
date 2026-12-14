// PowerShell atomic command splitter: quotes, here-strings, `#` / `<#...#>` comments, backtick escapes and `$(...)`.

use super::types::{Atom, take_balanced_paren};

// Parse PowerShell text into flat atoms, recursively extracting `$(...)` and `@(...)` subexpressions.
pub(super) fn parse(src: &str, out: &mut Vec<Atom>) {
    let mut subs: Vec<String> = Vec::new();
    let bytes = src.as_bytes();
    let mut i = 0usize;
    let mut cur_words: Vec<String> = Vec::new();
    let mut cur_redirs: Vec<String> = Vec::new();
    let mut word = String::new();
    let mut in_word = false;
    let mut expect_redir = false;
    let mut piped_in = false;

    let flush_word = |word: &mut String,
                      in_word: &mut bool,
                      cur_words: &mut Vec<String>,
                      cur_redirs: &mut Vec<String>,
                      expect_redir: &mut bool| {
        if !*in_word {
            return;
        }
        let taken = std::mem::take(word);
        *in_word = false;
        if *expect_redir {
            *expect_redir = false;
            cur_redirs.push(taken);
            return;
        }
        cur_words.push(taken);
    };

    let flush_atom = |cur_words: &mut Vec<String>,
                      cur_redirs: &mut Vec<String>,
                      piped_in: &mut bool,
                      piped_out: bool,
                      out: &mut Vec<Atom>| {
        // Drop leading call/dot-source operators (`& cmd`, `. script.ps1`).
        while cur_words
            .first()
            .is_some_and(|w| matches!(w.as_str(), "&" | "."))
            && cur_words.len() > 1
        {
            cur_words.remove(0);
        }
        if !cur_words.is_empty() || !cur_redirs.is_empty() {
            out.push(Atom {
                words: std::mem::take(cur_words),
                redirects: std::mem::take(cur_redirs),
                piped_in: *piped_in,
                piped_out,
            });
        }
        *piped_in = piped_out;
    };

    while i < bytes.len() {
        let rest = &src[i..];
        let Some(ch) = rest.chars().next() else {
            break;
        };

        // Block comment `<# ... #>`.
        if let Some(after) = rest.strip_prefix("<#") {
            flush_word(
                &mut word,
                &mut in_word,
                &mut cur_words,
                &mut cur_redirs,
                &mut expect_redir,
            );
            i = match after.find("#>") {
                Some(end) => i + 2 + end + 2,
                None => bytes.len(),
            };
            continue;
        }

        // Line comment `# ...`.
        if ch == '#' && !in_word {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }

        // Here-strings `@'...'@` and `@"..."@`.
        if rest.starts_with("@'") || rest.starts_with("@\"") {
            let quote = bytes[i + 1];
            in_word = true;
            i += 2;
            if i < bytes.len() && bytes[i] == b'\r' {
                i += 1;
            }
            if i < bytes.len() && bytes[i] == b'\n' {
                i += 1;
            }
            let close = if quote == b'\'' { "'@" } else { "\"@" };
            let start = i;
            let mut body_end = bytes.len();
            while i < bytes.len() {
                if src[i..].starts_with(close) && (i == start || bytes[i - 1] == b'\n') {
                    body_end = i;
                    i += 2;
                    break;
                }
                i += src[i..].chars().next().unwrap().len_utf8();
            }
            let body = &src[start..body_end];
            if quote == b'"' {
                extract_subs(body, &mut subs);
            }
            word.push_str(body);
            continue;
        }

        match ch {
            '\'' => {
                in_word = true;
                i += 1;
                while i < bytes.len() {
                    if bytes[i] == b'\'' {
                        if i + 1 < bytes.len() && bytes[i + 1] == b'\'' {
                            word.push('\'');
                            i += 2;
                            continue;
                        }
                        i += 1;
                        break;
                    }
                    let c = src[i..].chars().next().unwrap();
                    word.push(c);
                    i += c.len_utf8();
                }
            }
            '"' => {
                in_word = true;
                i += 1;
                while i < bytes.len() {
                    let c = src[i..].chars().next().unwrap();
                    if c == '"' {
                        if i + 1 < bytes.len() && bytes[i + 1] == b'"' {
                            word.push('"');
                            i += 2;
                            continue;
                        }
                        i += 1;
                        break;
                    }
                    if c == '`' && i + 1 < bytes.len() {
                        let next = src[i + 1..].chars().next().unwrap();
                        word.push(next);
                        i += 1 + next.len_utf8();
                        continue;
                    }
                    if c == '$' && src[i + 1..].starts_with('(') {
                        let (body, end) = take_balanced_paren(src, i + 1);
                        subs.push(body);
                        word.push_str(&src[i..end]);
                        i = end;
                        continue;
                    }
                    word.push(c);
                    i += c.len_utf8();
                }
            }
            '`' => {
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
            '$' | '@' if rest.as_bytes().get(1) == Some(&b'(') => {
                in_word = true;
                let (body, end) = take_balanced_paren(src, i + 1);
                subs.push(body);
                word.push_str(&src[i..end]);
                i = end;
            }
            '>' => {
                if in_word && matches!(word.as_str(), "1" | "2" | "3" | "4" | "5" | "6" | "*") {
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
                if i < bytes.len() && bytes[i] == b'>' {
                    i += 1;
                }
                if i < bytes.len() && bytes[i] == b'&' {
                    i += 1;
                    continue;
                }
                expect_redir = true;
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
                    flush_atom(&mut cur_words, &mut cur_redirs, &mut piped_in, false, out);
                    i += 2;
                } else {
                    flush_atom(&mut cur_words, &mut cur_redirs, &mut piped_in, true, out);
                    i += 1;
                }
            }
            '&' if rest.starts_with("&&") => {
                flush_word(
                    &mut word,
                    &mut in_word,
                    &mut cur_words,
                    &mut cur_redirs,
                    &mut expect_redir,
                );
                flush_atom(&mut cur_words, &mut cur_redirs, &mut piped_in, false, out);
                i += 2;
            }
            ';' | '(' | ')' | '{' | '}' | '\n' | '\r' => {
                flush_word(
                    &mut word,
                    &mut in_word,
                    &mut cur_words,
                    &mut cur_redirs,
                    &mut expect_redir,
                );
                flush_atom(&mut cur_words, &mut cur_redirs, &mut piped_in, false, out);
                i += if ch == '\r' && i + 1 < bytes.len() && bytes[i + 1] == b'\n' {
                    2
                } else {
                    1
                };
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
    flush_atom(&mut cur_words, &mut cur_redirs, &mut piped_in, false, out);

    for sub in subs {
        parse(&sub, out);
    }
}

fn extract_subs(text: &str, subs: &mut Vec<String>) {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'$' && text[i + 1..].starts_with('(') {
            let (body, end) = take_balanced_paren(text, i + 1);
            subs.push(body);
            i = end;
        } else {
            i += text[i..].chars().next().unwrap().len_utf8();
        }
    }
}
