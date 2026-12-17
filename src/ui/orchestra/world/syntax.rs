// One-line-one-message `@` speech parser.

// A parsed line from a role's assistant reply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Line {
    // Inner monologue: logged, never delivered.
    Thought { raw: String },

    // Utterance addressed to one or more `@target`s.
    Speech {
        targets: Vec<String>,
        body: String,
        raw: String,
    },
}

// One fully parsed reply. Parsing happens once here; settlement, the judge, and the web view all
// read these lines instead of re-parsing the raw text.
#[derive(Debug, Clone)]
pub(crate) struct Reply {
    pub from: String,
    pub raw: String,
    pub lines: Vec<Line>,
}

// Parse every `(sender, raw)` reply once and return them ordered by sender for reproducible
// drop draws and event logs regardless of thread finish order.
pub(crate) fn parse_reply(mut replies: Vec<(String, String)>) -> Vec<Reply> {
    replies.sort_by(|a, b| a.0.cmp(&b.0));
    replies
        .into_iter()
        .map(|(from, raw)| Reply {
            lines: parse_lines(&raw),
            from,
            raw,
        })
        .collect()
}

fn parse_lines(text: &str) -> Vec<Line> {
    let mut out = Vec::new();
    for raw_line in text.lines() {
        let trimmed = raw_line.trim_start();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(speech) = parse_speech_line(trimmed, raw_line) {
            out.push(speech);
        } else {
            out.push(Line::Thought {
                raw: raw_line.to_string(),
            });
        }
    }
    out
}

fn parse_speech_line(trimmed: &str, raw_line: &str) -> Option<Line> {
    let mut rest = trimmed;
    if !starts_with_at(rest) {
        return None;
    }

    let mut targets = Vec::new();
    while let Some(after_at) = strip_at(rest) {
        let name_end = after_at
            .find(|c: char| c.is_whitespace() || matches!(c, ':' | '：' | '@' | '＠'))
            .unwrap_or(after_at.len());
        let name = &after_at[..name_end];
        if name.is_empty() {
            break;
        }
        targets.push(name.to_string());
        let after_name = &after_at[name_end..];
        let next = after_name.trim_start();
        if starts_with_at(next) {
            rest = next;
            continue;
        }
        rest = after_name;
        break;
    }

    if targets.is_empty() {
        return None;
    }

    let mut body = rest.trim_start();
    if let Some(stripped) = body.strip_prefix(':').or_else(|| body.strip_prefix('：')) {
        body = stripped.trim_start();
    }
    let body = body.trim_end();

    if body.is_empty() {
        return None;
    }

    Some(Line::Speech {
        targets,
        body: body.to_string(),
        raw: raw_line.to_string(),
    })
}

fn starts_with_at(s: &str) -> bool {
    s.starts_with('@') || s.starts_with('＠')
}

fn strip_at(s: &str) -> Option<&str> {
    s.strip_prefix('@').or_else(|| s.strip_prefix('＠'))
}
