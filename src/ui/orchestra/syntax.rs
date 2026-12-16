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

// Parse an assistant reply into thoughts and `@` speeches, one line at a time.
pub(crate) fn parse_reply(text: &str) -> Vec<Line> {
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

    // Optional single half-width or full-width colon between targets and message body.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_blueprint_speech_and_thoughts() {
        let reply = "\
赵太爷今天脸色不对。
  @小芳 你爹今天找你说什么了？
得留个心眼。
@小芳 @王胡 你俩认识一下。
＠赵家：太爷，我明天来帮工。
心里想着 @小芳 但这不是发言。
";
        let lines = parse_reply(reply);
        assert_eq!(lines.len(), 6);
        assert_eq!(
            lines[0],
            Line::Thought {
                raw: "赵太爷今天脸色不对。".to_string()
            }
        );
        assert_eq!(
            lines[1],
            Line::Speech {
                targets: vec!["小芳".to_string()],
                body: "你爹今天找你说什么了？".to_string(),
                raw: "  @小芳 你爹今天找你说什么了？".to_string(),
            }
        );
        assert_eq!(
            lines[2],
            Line::Thought {
                raw: "得留个心眼。".to_string()
            }
        );
        assert_eq!(
            lines[3],
            Line::Speech {
                targets: vec!["小芳".to_string(), "王胡".to_string()],
                body: "你俩认识一下。".to_string(),
                raw: "@小芳 @王胡 你俩认识一下。".to_string(),
            }
        );
        assert_eq!(
            lines[4],
            Line::Speech {
                targets: vec!["赵家".to_string()],
                body: "太爷，我明天来帮工。".to_string(),
                raw: "＠赵家：太爷，我明天来帮工。".to_string(),
            }
        );
        assert_eq!(
            lines[5],
            Line::Thought {
                raw: "心里想着 @小芳 但这不是发言。".to_string()
            }
        );
    }

    #[test]
    fn handles_colon_and_empty_body() {
        let lines = parse_reply("@A: hello\n@B\n@  hi");
        assert_eq!(
            lines,
            vec![
                Line::Speech {
                    targets: vec!["A".to_string()],
                    body: "hello".to_string(),
                    raw: "@A: hello".to_string(),
                },
                Line::Thought {
                    raw: "@B".to_string()
                },
                Line::Thought {
                    raw: "@  hi".to_string()
                },
            ]
        );
    }
}
