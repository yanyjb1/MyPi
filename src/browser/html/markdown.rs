// A page's tree as Markdown: the prose, with the furniture gone and the controls left to a list.

use super::tree::{self, Dom};

// Whole subtrees that are never prose: a script's payload, a navigation bar, a page's own footer.
const DROP: [&str; 13] = [
    "script", "style", "noscript", "template", "svg", "canvas", "iframe", "object", "embed", "nav",
    "footer", "aside", "form",
];

// Class and role tokens that name chrome rather than prose on most sites.
const CHROME: [&str; 14] = [
    "nav",
    "navbar",
    "menu",
    "sidebar",
    "breadcrumb",
    "footer",
    "cookie",
    "advert",
    "ads",
    "share",
    "social",
    "subscribe",
    "newsletter",
    "related",
];

pub(crate) fn html_to_markdown(html: &str) -> String {
    let dom = tree::parse(html);
    let mut writer = Writer {
        dom: &dom,
        out: String::new(),
        gap: false,
        fresh: true,
    };
    writer.blocks(dom.root());
    collapse_blank(&writer.out)
}

struct Writer<'a> {
    dom: &'a Dom,
    out: String,
    gap: bool,   // whitespace stood between the last word and the next one
    fresh: bool, // nothing has been written yet
}

impl Writer<'_> {
    fn blocks(&mut self, parent: usize) {
        for child in self.dom.children(parent).to_vec() {
            self.block(child, 0);
        }
    }

    fn block(&mut self, node: usize, depth: usize) {
        let Some(name) = self.dom.name(node) else {
            self.words(self.dom.text(node).unwrap_or_default());
            return;
        };
        if DROP.contains(&name) || CHROME.iter().any(|token| self.dom.has_class(node, token)) {
            return;
        }
        match name {
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                let level = name.as_bytes()[1] - b'0';
                self.blank();
                self.out.push_str(&"#".repeat(level as usize));
                self.out.push(' ');
                self.inline_children(node);
                self.blank();
            }
            "ul" | "ol" => {
                self.list(node, depth, name == "ol");
            }
            "blockquote" => {
                self.blank();
                let mut quoted = Writer {
                    dom: self.dom,
                    out: String::new(),
                    gap: false,
                    fresh: true,
                };
                quoted.blocks(node);
                for line in collapse_blank(&quoted.out).lines() {
                    if line.trim().is_empty() {
                        self.out.push_str(">\n");
                        continue;
                    }
                    self.out.push_str("> ");
                    self.out.push_str(line);
                    self.out.push('\n');
                }
                self.blank();
            }
            "pre" => {
                self.blank();
                self.out.push_str("```\n");
                let raw = self.dom.raw_text(node);
                self.out.push_str(raw.trim_matches('\n'));
                self.out.push_str("\n```\n");
                self.blank();
            }
            "table" => self.table(node),
            "br" => self.line(),
            "hr" => {
                self.blank();
                self.out.push_str("---\n");
                self.blank();
            }
            "button" | "summary" | "label" => self.inline_children(node),
            "input" | "select" | "textarea" => {}
            other if tree::BLOCKS.contains(&other) => {
                self.blank();
                self.inline_children(node);
                self.blank();
            }
            _ => self.inline(node),
        }
    }

    fn list(&mut self, node: usize, depth: usize, ordered: bool) {
        self.blank();
        let marker = if ordered { "1. " } else { "- " };
        for child in self.dom.children(node).to_vec() {
            if self.dom.name(child) != Some("li") {
                continue;
            }
            self.out.push_str(&"  ".repeat(depth));
            self.out.push_str(marker);
            self.gap = false;
            let mut body = Writer {
                dom: self.dom,
                out: String::new(),
                gap: false,
                fresh: true,
            };
            for item in self.dom.children(child).to_vec() {
                if self.dom.name(item).is_some_and(|n| n == "ul" || n == "ol") {
                    continue;
                }
                body.block(item, 0);
            }
            self.out.push_str(collapse_blank(&body.out).trim());
            self.out.push('\n');
            for item in self.dom.children(child).to_vec() {
                if self.dom.name(item).is_some_and(|n| n == "ul" || n == "ol") {
                    self.list(item, depth + 1, self.dom.name(item) == Some("ol"));
                }
            }
        }
        self.blank();
    }

    // A table is rows of cells, one line each, because the Markdown table syntax costs tokens and most pages write spans it cannot hold.
    fn table(&mut self, node: usize) {
        let mut rows = Vec::new();
        self.dom.tags(node, "tr", &mut rows);
        let lines: Vec<String> = rows
            .iter()
            .filter_map(|&row| {
                let mut cells = Vec::new();
                for &cell in self.dom.children(row) {
                    if !matches!(self.dom.name(cell), Some("td") | Some("th")) {
                        continue;
                    }
                    let text = self.dom.text_of(cell);
                    if !text.is_empty() {
                        cells.push(text);
                    }
                }
                (!cells.is_empty()).then(|| cells.join(" | "))
            })
            .collect();
        if lines.is_empty() {
            return;
        }
        self.blank();
        for line in lines {
            self.out.push_str(&line);
            self.out.push('\n');
        }
        self.blank();
    }

    fn inline_children(&mut self, node: usize) {
        for child in self.dom.children(node).to_vec() {
            self.inline(child);
        }
    }

    fn inline(&mut self, node: usize) {
        let Some(name) = self.dom.name(node) else {
            self.words(self.dom.text(node).unwrap_or_default());
            return;
        };
        if DROP.contains(&name) || CHROME.iter().any(|token| self.dom.has_class(node, token)) {
            return;
        }
        match name {
            "br" => self.line(),
            "img" => {
                let alt = self.dom.attr(node, "alt").unwrap_or_default();
                match self.dom.attr(node, "src") {
                    Some(src) if !src.starts_with("data:") => {
                        self.out.push_str("![");
                        self.out.push_str(alt);
                        self.out.push_str("](");
                        self.out.push_str(src);
                        self.out.push(')');
                    }
                    _ => self.words(alt),
                }
            }
            "a" => match self.dom.attr(node, "href") {
                Some(href) if !href.starts_with("javascript:") => {
                    let text = self.dom.text_of(node);
                    self.out.push('[');
                    if text.is_empty() {
                        self.out.push_str(href);
                    } else {
                        self.out.push_str(&text);
                    }
                    self.out.push_str("](");
                    self.out.push_str(href);
                    self.out.push(')');
                    self.gap = true;
                }
                _ => self.inline_children(node),
            },
            "strong" | "b" => self.wrapped(node, "**"),
            "em" | "i" => self.wrapped(node, "*"),
            "del" | "s" | "strike" => self.wrapped(node, "~~"),
            "code" => {
                let text = self.dom.text_of(node);
                if text.is_empty() {
                    return;
                }
                self.word(&format!("`{text}`"));
            }
            "input" | "select" | "textarea" => {}
            "p" | "div" | "section" | "article" | "main" | "header" | "figure" | "figcaption"
            | "li" | "td" | "th" => {
                self.blank();
                self.inline_children(node);
                self.blank();
            }
            _ => self.inline_children(node),
        }
    }

    fn wrapped(&mut self, node: usize, mark: &str) {
        let text = self.dom.text_of(node);
        if text.is_empty() {
            return;
        }
        self.word(&format!("{mark}{text}{mark}"));
    }

    fn words(&mut self, raw: &str) {
        if raw.is_empty() {
            return;
        }
        if raw.starts_with(char::is_whitespace) {
            self.gap = true;
        }
        let mut first = true;
        for word in raw.split_whitespace() {
            if !first {
                self.gap = true;
            }
            self.word(word);
            first = false;
        }
    }

    fn word(&mut self, word: &str) {
        if self.gap {
            let Some(last) = self.out.chars().last() else {
                self.gap = false;
                self.fresh = false;
                self.out.push_str(word);
                return;
            };
            let joins =
                !last.is_whitespace() && !tree::cjk(Some(last)) && !tree::cjk(word.chars().next());
            if joins {
                self.out.push(' ');
            }
        }
        self.out.push_str(word);
        self.gap = false;
        self.fresh = false;
    }

    fn line(&mut self) {
        while self.out.ends_with(' ') {
            self.out.pop();
        }
        if !self.out.is_empty() && !self.out.ends_with('\n') {
            self.out.push('\n');
        }
        self.gap = false;
    }

    // One blank line between blocks, and none before the first.
    fn blank(&mut self) {
        while self.out.ends_with(' ') || self.out.ends_with('\n') {
            self.out.pop();
        }
        if self.fresh || self.out.is_empty() {
            return;
        }
        self.out.push_str("\n\n");
        self.gap = false;
    }
}

// A page's gaps are line breaks, not a wall of them: no run of blank lines survives twice.
fn collapse_blank(markdown: &str) -> String {
    let mut out = String::with_capacity(markdown.len());
    let mut blank = false;
    for line in markdown.split('\n') {
        if line.trim().is_empty() {
            if blank {
                continue;
            }
            blank = true;
        } else {
            blank = false;
        }
        out.push_str(line.trim_end());
        out.push('\n');
    }
    out.trim_end().to_string() + "\n"
}
