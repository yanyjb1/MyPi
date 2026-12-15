// PowerShell atomic command splitter: quotes, here-strings, `#` / `<#...#>` comments, backtick escapes and `$(...)`.

use super::types::{Atom, AtomBuilder, MAX_DEPTH, extract_subs, take_balanced_paren};

// Leading PowerShell control keywords that introduce a clause rather than a command verb.
const LEAD_KEYWORDS: &[&str] = &[
    "if", "elseif", "else", "foreach", "for", "while", "until", "switch", "try", "catch",
    "finally", "do",
];

// Parse PowerShell text into flat atoms, recursively extracting `$(...)`, `@(...)`, `-Command`, `-EncodedCommand`, and `iex`.
pub(super) fn parse(src: &str, depth: u8, out: &mut Vec<Atom>) {
    if depth >= MAX_DEPTH {
        return;
    }
    let start_len = out.len();
    let mut subs: Vec<String> = Vec::new();
    let mut b = AtomBuilder::default();
    let bytes = src.as_bytes();
    let mut i = 0usize;

    while i < bytes.len() {
        let rest = &src[i..];
        let Some(ch) = rest.chars().next() else {
            break;
        };

        // Block comment `<# ... #>`.
        if let Some(after) = rest.strip_prefix("<#") {
            b.flush_word();
            i = match after.find("#>") {
                Some(end) => i + 2 + end + 2,
                None => bytes.len(),
            };
            continue;
        }

        // Line comment `# ...`.
        if ch == '#' && !b.in_word {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }

        // Here-strings `@'...'@` and `@"..."@`.
        if rest.starts_with("@'") || rest.starts_with("@\"") {
            b.has_heredoc = true;
            let quote = bytes[i + 1];
            b.in_word = true;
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
                extract_subs(body, false, &mut subs);
            }
            b.push_str(body);
            continue;
        }

        match ch {
            '\'' => {
                b.in_word = true;
                i += 1;
                while i < bytes.len() {
                    if bytes[i] == b'\'' {
                        if i + 1 < bytes.len() && bytes[i + 1] == b'\'' {
                            b.push('\'');
                            i += 2;
                            continue;
                        }
                        i += 1;
                        break;
                    }
                    let c = src[i..].chars().next().unwrap();
                    b.push(c);
                    i += c.len_utf8();
                }
            }
            '"' => {
                b.in_word = true;
                i += 1;
                while i < bytes.len() {
                    let c = src[i..].chars().next().unwrap();
                    if c == '"' {
                        if i + 1 < bytes.len() && bytes[i + 1] == b'"' {
                            b.push('"');
                            i += 2;
                            continue;
                        }
                        i += 1;
                        break;
                    }
                    if c == '`' && i + 1 < bytes.len() {
                        let next = src[i + 1..].chars().next().unwrap();
                        b.push(next);
                        i += 1 + next.len_utf8();
                        continue;
                    }
                    if c == '$' && src[i + 1..].starts_with('(') {
                        let (body, end) = take_balanced_paren(src, i + 1);
                        subs.push(body);
                        b.push_str(&src[i..end]);
                        i = end;
                        continue;
                    }
                    b.push(c);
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
                        b.push(next);
                        i += next.len_utf8();
                    }
                }
            }
            '$' | '@' if rest.as_bytes().get(1) == Some(&b'(') => {
                let (body, end) = take_balanced_paren(src, i + 1);
                subs.push(body);
                b.push_str(&src[i..end]);
                i = end;
            }
            '>' => {
                if b.in_word && matches!(b.word.as_str(), "1" | "2" | "3" | "4" | "5" | "6" | "*") {
                    b.clear_word();
                } else {
                    b.flush_word();
                }
                i += 1;
                if i < bytes.len() && bytes[i] == b'>' {
                    i += 1;
                }
                if i < bytes.len() && bytes[i] == b'&' {
                    i += 1;
                    continue;
                }
                b.expect_redir = Some(true);
            }
            '|' => {
                if rest.starts_with("||") {
                    b.flush_atom(false, out, strip_leads);
                    i += 2;
                } else {
                    b.flush_atom(true, out, strip_leads);
                    i += 1;
                }
            }
            '&' if rest.starts_with("&&") => {
                b.flush_atom(false, out, strip_leads);
                i += 2;
            }
            ';' | '(' | ')' | '{' | '}' | '\n' | '\r' => {
                b.flush_atom(false, out, strip_leads);
                i += if ch == '\r' && i + 1 < bytes.len() && bytes[i + 1] == b'\n' {
                    2
                } else {
                    1
                };
            }
            c if c.is_whitespace() => {
                b.flush_word();
                i += c.len_utf8();
            }
            c => {
                b.push(c);
                i += c.len_utf8();
            }
        }
    }

    b.flush_atom(false, out, strip_leads);

    // Unpack inline PowerShell strings from `pwsh/powershell -c/-Command/-EncodedCommand` and `iex`.
    for atom in &out[start_len..] {
        collect_inline_pwsh(&atom.words, &mut subs);
    }

    for sub in subs {
        parse(&sub, depth + 1, out);
    }
}

// Drop leading call/dot-source operators (`& cmd`, `. script.ps1`) and control-flow keywords.
fn strip_leads(words: &mut Vec<String>) {
    while let Some(first) = words.first() {
        let lower = first.to_ascii_lowercase();
        let drop_op = matches!(first.as_str(), "&" | ".") && words.len() > 1;
        let drop_kw = LEAD_KEYWORDS.contains(&lower.as_str());
        if drop_op || drop_kw {
            words.remove(0);
            continue;
        }
        break;
    }
}

fn collect_inline_pwsh(words: &[String], subs: &mut Vec<String>) {
    let Some(first) = words.first() else {
        return;
    };
    let base = first.rsplit(['/', '\\']).next().unwrap_or(first);
    let lower = base.to_ascii_lowercase();
    let verb = lower.strip_suffix(".exe").unwrap_or(&lower);
    if matches!(verb, "iex" | "invoke-expression") {
        let rest = words[1..]
            .iter()
            .filter(|w| !w.eq_ignore_ascii_case("-command"))
            .cloned()
            .collect::<Vec<_>>()
            .join(" ");
        if !rest.trim().is_empty() {
            subs.push(rest);
        }
        return;
    }
    if matches!(verb, "pwsh" | "powershell") {
        let mut j = 1usize;
        while j < words.len() {
            let flag = words[j].to_ascii_lowercase();
            if matches!(flag.as_str(), "-c" | "-cmd" | "-command") {
                if let Some(script) = words.get(j + 1)
                    && !script.trim().is_empty()
                {
                    subs.push(script.clone());
                }
                return;
            }
            if matches!(
                flag.as_str(),
                "-e" | "-ec" | "-enc" | "-encodedcommand" | "-encoded"
            ) {
                if let Some(encoded) = words.get(j + 1)
                    && let Some(decoded) = decode_utf16le_base64(encoded)
                    && !decoded.trim().is_empty()
                {
                    subs.push(decoded);
                }
                return;
            }
            j += 1;
        }
    }
}

// Decode a PowerShell `-EncodedCommand` payload (standard Base64 over UTF-16LE bytes).
fn decode_utf16le_base64(input: &str) -> Option<String> {
    let mut raw: Vec<u8> = Vec::with_capacity(input.len() * 3 / 4);
    let mut buf = 0u32;
    let mut bits = 0u8;
    for b in input.bytes() {
        if b.is_ascii_whitespace() {
            continue;
        }
        if b == b'=' {
            break;
        }
        let val = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        buf = (buf << 6) | u32::from(val);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            raw.push(((buf >> bits) & 0xff) as u8);
        }
    }
    let (pairs, rem) = raw.as_chunks::<2>();
    if pairs.is_empty() || !rem.is_empty() {
        return None;
    }
    let units: Vec<u16> = pairs
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .collect();
    String::from_utf16(&units).ok()
}
