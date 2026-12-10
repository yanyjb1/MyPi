// Every picture an assistant block wrote: the images inside its `figures` fences, and the plain markdown images in its prose.

// One picture as the text named it: a caption, and the address to read it from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub caption: String,
    pub url: String,
}

// Where a picture has to be read from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Web,
    Local,
}

// Where one address has to be read from.
pub fn origin(url: &str) -> Origin {
    if url.starts_with("http://") || url.starts_with("https://") {
        Origin::Web
    } else {
        Origin::Local
    }
}

// Every picture of one text, in the order it wrote them; an ordinary code block names none.
pub fn of(text: &str) -> Vec<Picture> {
    let mut out = Vec::new();
    let mut fence: Option<Fence> = None;
    for line in text.lines() {
        match &fence {
            Some(open) if open.closes(line) => fence = None,
            Some(open) if open.figures => out.extend(on_line(line)),
            Some(_) => {}
            None => match Fence::opens(line) {
                Some(open) => fence = Some(open),
                None => out.extend(on_line(line)),
            },
        }
    }
    out
}

// A fence that is open, and whether it is the one block this page reads.
struct Fence {
    mark: char,
    figures: bool,
}

impl Fence {
    // The fence this line opens, if any.
    fn opens(line: &str) -> Option<Fence> {
        let trimmed = line.trim_start();
        let mark = trimmed.chars().next().filter(|c| *c == '`' || *c == '~')?;
        let run = trimmed.chars().take_while(|c| *c == mark).count();
        if run < 3 {
            return None;
        }
        let info = trimmed[run..].trim();
        Some(Fence {
            mark,
            figures: info.eq_ignore_ascii_case("figures"),
        })
    }

    // Whether this line closes it: the same mark, again at least three of them, and nothing else.
    fn closes(&self, line: &str) -> bool {
        let trimmed = line.trim();
        let run = trimmed.chars().take_while(|c| *c == self.mark).count();
        run >= 3 && run == trimmed.chars().count()
    }
}

// Every `![caption](url)` on one line.
fn on_line(line: &str) -> Vec<Picture> {
    let mut out = Vec::new();
    let mut rest = line;
    while let Some(start) = rest.find("![") {
        let after = &rest[start + 2..];
        let Some(close) = after.find(']') else {
            break;
        };
        let caption = &after[..close];
        let tail = &after[close + 1..];
        let Some(tail) = tail.strip_prefix('(') else {
            rest = tail;
            continue;
        };
        let Some(end) = tail.find(')') else {
            break;
        };
        let url = tail[..end].split_whitespace().next().unwrap_or_default();
        if !url.is_empty() {
            out.push(Picture {
                caption: caption.trim().to_string(),
                url: url.to_string(),
            });
        }
        rest = &tail[end + 1..];
    }
    out
}
