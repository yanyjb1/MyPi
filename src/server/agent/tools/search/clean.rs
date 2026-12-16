// One blob of markup as one plain line: style and script dropped whole, tags removed, references decoded, whitespace folded.

// What a source writes under a title, and the tail it is cut at.
pub(crate) fn plain(raw: &str, max: usize) -> String {
    let bare = strip_tags(&strip_blocks(raw));
    let text = crate::platform::entities::decode(&bare);
    let mut out = String::with_capacity(text.len());
    let mut spaced = true;
    for ch in text.chars() {
        if ch.is_whitespace() {
            if !spaced {
                out.push(' ');
                spaced = true;
            }
            continue;
        }
        out.push(ch);
        spaced = false;
    }
    let trimmed = out.trim();
    if trimmed.chars().count() <= max {
        return trimmed.to_string();
    }
    let head: String = trimmed.chars().take(max).collect();
    format!("{}…", head.trim_end())
}

// The tags removed and the words between them kept; a reference stays encoded here, so `&lt;b&gt;` stays text rather than becoming a tag.
fn strip_tags(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut in_tag = false;
    for ch in raw.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if in_tag => {}
            c => out.push(c),
        }
    }
    out
}

// A page's style and script blocks removed with their content: a description may embed a stylesheet, and none of it is words.
fn strip_blocks(raw: &str) -> String {
    let lower = raw.to_ascii_lowercase();
    let mut out = String::with_capacity(raw.len());
    let mut at = 0usize;
    while let Some((start, end)) = find_block(&lower, at) {
        out.push_str(&raw[at..start]);
        at = end;
    }
    out.push_str(&raw[at..]);
    out
}

// The next block to drop, as its start and the byte just past its closer.
fn find_block(lower: &str, from: usize) -> Option<(usize, usize)> {
    let mut earliest: Option<(usize, usize)> = None;
    for tag in ["style", "script"] {
        let open_tag = format!("<{tag}");
        let close_tag = format!("</{tag}");
        if let Some(start) = lower[from..].find(&open_tag).map(|i| i + from)
            && earliest.is_none_or(|(best, _)| start < best)
            && let Some(close) = lower[start..].find(&close_tag).map(|i| i + start)
            && let Some(end) = lower[close..].find('>').map(|i| i + close + 1)
        {
            earliest = Some((start, end));
        }
    }
    earliest
}
