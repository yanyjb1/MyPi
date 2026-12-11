// One image result: the words it carries, where the file is, and the page that shows it.

// The shortest side a picture must reach to be worth showing the model.
pub(super) const MIN_SIDE: u32 = 250;

// Ask for extra hits since some are dropped by size, but never past the cap nor below the count asked.
pub(super) fn overscan(limit: usize, cap: usize) -> usize {
    (limit.saturating_mul(2)).min(cap).max(limit)
}

// A caption longer than this is cut: an image source's description can carry a page of prose, and the model needs a line.
const CAPTION_MAX: usize = 200;

#[derive(Debug, Clone)]
pub(super) struct ImageHit {
    pub caption: String,
    pub image_url: String,
    pub source_url: String,
    pub provider: String,
}

impl ImageHit {
    pub(super) fn new(
        caption: impl Into<String>,
        image_url: impl Into<String>,
        source_url: impl Into<String>,
        provider: impl Into<String>,
    ) -> Self {
        Self {
            caption: clean(&caption.into()),
            image_url: image_url.into(),
            source_url: source_url.into(),
            provider: provider.into(),
        }
    }
}

// A caption as one plain line: style and script blocks dropped whole, references decoded, tags dropped, whitespace folded, and the tail cut.
pub(super) fn clean(raw: &str) -> String {
    let decoded = crate::platform::entities::decode(&strip_blocks(raw));
    let mut out = String::with_capacity(decoded.len());
    let mut in_tag = false;
    let mut spaced = true;
    for ch in decoded.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if in_tag => {}
            c if c.is_whitespace() => {
                if !spaced {
                    out.push(' ');
                    spaced = true;
                }
            }
            c => {
                out.push(c);
                spaced = false;
            }
        }
    }
    let trimmed = out.trim();
    if trimmed.chars().count() <= CAPTION_MAX {
        return trimmed.to_string();
    }
    let head: String = trimmed.chars().take(CAPTION_MAX).collect();
    format!("{}…", head.trim_end())
}

// A page's style and script blocks removed with their content: a file description may embed a stylesheet, and none of it is words.
fn strip_blocks(raw: &str) -> String {
    let lower = raw.to_ascii_lowercase();
    let mut out = String::with_capacity(raw.len());
    let mut at = 0usize;
    while let Some(open) = find_block(&lower, at) {
        out.push_str(&raw[at..open.0]);
        at = open.1;
    }
    out.push_str(&raw[at..]);
    out
}

// The next block to drop, as its start and the byte just past its closer.
fn find_block(lower: &str, from: usize) -> Option<(usize, usize)> {
    let mut earliest: Option<(usize, usize, &str)> = None;
    for tag in ["style", "script"] {
        let open_tag = format!("<{tag}");
        let close_tag = format!("</{tag}");
        if let Some(start) = lower[from..].find(&open_tag).map(|i| i + from)
            && earliest.is_none_or(|(best, _, _)| start < best)
            && let Some(close) = lower[start..].find(&close_tag).map(|i| i + start)
            && let Some(end) = lower[close..].find('>').map(|i| i + close + 1)
        {
            earliest = Some((start, end, tag));
        }
    }
    earliest.map(|(start, end, _)| (start, end))
}
