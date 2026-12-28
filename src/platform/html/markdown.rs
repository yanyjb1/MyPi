// A page's tree as Markdown: the prose, with the controls left to a list.

use crate::platform::url;

use super::dom::{self as tree, Dom};
use super::filter::{FilterMask, Region};

// A page can nest deeper than the call stack holds, so past this depth a node answers its text alone.
const DEPTH: usize = 200;

// The page's prose as Markdown (for already-filtered HTML from `browser`).
#[cfg_attr(not(feature = "browser"), allow(dead_code))]
pub(crate) fn html_to_markdown(html: &str, address: &str) -> String {
    let dom = tree::parse(html);
    let mut writer = Writer {
        dom: &dom,
        mask: None,
        base: (!address.is_empty()).then_some(address),
        out: String::new(),
        gap: false,
        fresh: true,
        level: 0,
    };
    writer.blocks(dom.root());
    collapse_blank(&writer.out)
}

// Parse raw HTML, apply global noise + site-rule filters, and render the kept regions to Markdown (for `fetch`).
pub(crate) fn render(html: &str, address: &str, regions: &[Region<'_>]) -> String {
    let dom = tree::parse(html);
    let mask = FilterMask::apply(&dom, regions);
    let mut writer = Writer {
        dom: &dom,
        mask: Some(&mask),
        base: (!address.is_empty()).then_some(address),
        out: String::new(),
        gap: false,
        fresh: true,
        level: 0,
    };
    for &root in mask.roots() {
        writer.block(root, 0);
        writer.blank();
    }
    collapse_blank(&writer.out)
}

struct Writer<'a> {
    dom: &'a Dom,
    mask: Option<&'a FilterMask>,
    base: Option<&'a str>, // the page's own address, so a relative one is answered whole
    out: String,
    gap: bool,    // whitespace stood between the last word and the next one
    fresh: bool,  // nothing has been written yet
    level: usize, // how deep the walk stands, counted against DEPTH
}

impl<'a> Writer<'a> {
    fn nested(&self) -> Writer<'a> {
        Writer {
            dom: self.dom,
            mask: self.mask,
            base: self.base,
            out: String::new(),
            gap: false,
            fresh: true,
            level: self.level,
        }
    }

    fn is_ignored(&self, node: usize) -> bool {
        self.mask.is_some_and(|m| m.is_ignored(node))
    }

    fn is_plain(&self, node: usize) -> bool {
        self.mask.is_some_and(|m| m.is_plain(node))
    }

    fn blocks(&mut self, parent: usize) {
        for child in self.dom.children(parent).to_vec() {
            self.block(child, 0);
        }
    }

    fn block(&mut self, node: usize, depth: usize) {
        if self.is_ignored(node) {
            return;
        }
        if self.is_plain(node) {
            self.plain_text(node);
            return;
        }
        if self.level >= DEPTH {
            let text = self.dom.text_of(node);
            self.words(&text);
            return;
        }
        self.level += 1;
        self.opened(node, depth);
        self.level -= 1;
    }

    fn plain_text(&mut self, node: usize) {
        if self.is_ignored(node) {
            return;
        }
        let Some(name) = self.dom.name(node) else {
            self.words(self.dom.text(node).unwrap_or_default());
            return;
        };
        if name == "br" {
            self.line();
            return;
        }
        let is_block = tree::BLOCKS.contains(&name);
        if is_block {
            self.blank();
        }
        for child in self.dom.children(node).to_vec() {
            self.plain_text(child);
        }
        if is_block {
            self.blank();
        }
    }

    fn opened(&mut self, node: usize, depth: usize) {
        let Some(name) = self.dom.name(node) else {
            self.words(self.dom.text(node).unwrap_or_default());
            return;
        };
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
                let mut quoted = self.nested();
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
            "pre" => self.code(node),
            "table" => self.table(node),
            "br" => self.line(),
            "hr" => {
                self.blank();
                self.out.push_str("---\n");
                self.blank();
            }
            "label" => self.inline_children(node),
            "button" | "select" | "textarea" | "summary" | "input" => self.control(node, name),
            other if tree::BLOCKS.contains(&other) => {
                self.blank();
                self.blocks(node);
                self.blank();
            }
            _ => self.inline(node),
        }
    }

    // The fence outlasts every run of its own mark in the content, and the language is the one the page's highlighter named.
    fn code(&mut self, node: usize) {
        self.blank();
        let raw = self.dom.raw_text(node);
        let code = raw.trim_matches('\n');
        let fence = fence(code);
        self.out.push_str(&fence);
        if let Some(language) = self.language(node) {
            self.out.push_str(&language);
        }
        self.out.push('\n');
        self.out.push_str(code);
        self.out.push('\n');
        self.out.push_str(&fence);
        self.out.push('\n');
        self.blank();
    }

    fn language(&self, node: usize) -> Option<String> {
        let named = |class: &str| {
            class
                .split_whitespace()
                .find_map(|token| {
                    token
                        .strip_prefix("language-")
                        .or_else(|| token.strip_prefix("lang-"))
                })
                .map(str::to_string)
        };
        self.dom.attr(node, "class").and_then(named).or_else(|| {
            self.dom
                .find(node, "code")
                .and_then(|code| self.dom.attr(code, "class"))
                .and_then(named)
        })
    }

    fn list(&mut self, node: usize, depth: usize, ordered: bool) {
        self.blank();
        let marker = if ordered { "1. " } else { "- " };
        for child in self.dom.children(node).to_vec() {
            if self.is_ignored(child) || self.dom.name(child) != Some("li") {
                continue;
            }
            self.out.push_str(&"  ".repeat(depth));
            self.out.push_str(marker);
            self.gap = false;
            let mut body = self.nested();
            for item in self.dom.children(child).to_vec() {
                if self.dom.name(item).is_some_and(|n| n == "ul" || n == "ol") {
                    continue;
                }
                body.block(item, 0);
            }
            self.out.push_str(collapse_blank(&body.out).trim());
            self.out.push('\n');
            for item in self.dom.children(child).to_vec() {
                if !self.is_ignored(item)
                    && self.dom.name(item).is_some_and(|n| n == "ul" || n == "ol")
                {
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
            .filter(|&&row| !self.is_ignored(row))
            .filter_map(|&row| {
                let mut cells = Vec::new();
                for &cell in self.dom.children(row) {
                    if self.is_ignored(cell)
                        || !matches!(self.dom.name(cell), Some("td") | Some("th"))
                    {
                        continue;
                    }
                    let mut written = self.nested();
                    written.inline(cell);
                    let text = written.out.trim().replace('|', "\\|");
                    if !text.is_empty() {
                        cells.push(text);
                    }
                }
                (!cells.is_empty()).then(|| cells.join(" | "))
            })
            .collect();
        let caption = self.caption(node);
        if lines.is_empty() && caption.is_none() {
            return;
        }
        self.blank();
        for line in caption.into_iter().chain(lines) {
            self.out.push_str(&line);
            self.out.push('\n');
        }
        self.blank();
    }

    // A table's own title, which a reader sees above it and which the rows alone would drop.
    fn caption(&self, node: usize) -> Option<String> {
        let mut captions = Vec::new();
        self.dom.tags(node, "caption", &mut captions);
        let first = *captions.first()?;
        if self.is_ignored(first) {
            return None;
        }
        let mut written = self.nested();
        written.inline_children(first);
        let text = written.out.trim().replace('|', "\\|");
        (!text.is_empty()).then_some(text)
    }

    fn inline_children(&mut self, node: usize) {
        for child in self.dom.children(node).to_vec() {
            self.inline(child);
        }
    }

    fn inline(&mut self, node: usize) {
        if self.is_ignored(node) {
            return;
        }
        if self.is_plain(node) {
            self.plain_text(node);
            return;
        }
        if self.level >= DEPTH {
            let text = self.dom.text_of(node);
            self.words(&text);
            return;
        }
        self.level += 1;
        self.mark(node);
        self.level -= 1;
    }

    fn mark(&mut self, node: usize) {
        let Some(name) = self.dom.name(node) else {
            self.words(self.dom.text(node).unwrap_or_default());
            return;
        };
        match name {
            "br" => self.line(),
            "img" => {
                let alt = self.dom.attr(node, "alt").unwrap_or_default();
                match self.address(node) {
                    Some(src) => {
                        let src = self.absolute(&src);
                        self.word(&format!("![{alt}]({src})"));
                    }
                    None => self.words(alt),
                }
            }
            "a" => match self.dom.attr(node, "href") {
                Some(href) if !href.starts_with("javascript:") => {
                    let mut one = self.nested();
                    one.inline_children(node);
                    let label = tree::collapse(&one.out);
                    let destination = self.absolute(href);
                    let title = self.dom.attr(node, "title").unwrap_or_default();
                    let mut link = String::from("[");
                    link.push_str(if label.is_empty() {
                        &destination
                    } else {
                        &label
                    });
                    link.push_str("](");
                    link.push_str(&destination);
                    if !title.is_empty() {
                        link.push_str(" \"");
                        link.push_str(&title.replace('"', "\\\""));
                        link.push('"');
                    }
                    link.push(')');
                    self.word(&link);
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
            "button" | "select" | "textarea" | "summary" | "input" => self.control(node, name),
            "p" | "div" | "section" | "article" | "main" | "header" | "figure" | "figcaption"
            | "li" | "td" | "th" => {
                self.blank();
                self.inline_children(node);
                self.blank();
            }
            _ => self.inline_children(node),
        }
    }

    // Render a control in prose with its bare tag and label, stripped of all attributes.
    fn control(&mut self, node: usize, tag: &str) {
        let label = match tag {
            "input" => ["data-mypi-label", "value", "placeholder", "aria-label"]
                .iter()
                .find_map(|key| {
                    self.dom
                        .attr(node, key)
                        .map(tree::collapse)
                        .filter(|s| !s.is_empty())
                })
                .unwrap_or_default(),
            "textarea" => tree::collapse(&self.dom.raw_text(node)),
            _ => {
                let mut inner = self.nested();
                inner.inline_children(node);
                tree::collapse(&inner.out)
            }
        };
        if label.is_empty() {
            self.word(&format!("<{tag}>"));
        } else {
            self.word(&format!("<{tag}>{label}</{tag}>"));
        }
        self.gap = true;
    }

    // The mark of a phrase wraps everything the phrase holds, marks of its own included.
    fn wrapped(&mut self, node: usize, mark: &str) {
        let mut inner = self.nested();
        inner.inline_children(node);
        let text = tree::collapse(&inner.out);
        if text.is_empty() {
            return;
        }
        self.word(&format!("{mark}{text}{mark}"));
    }

    // The address an image is really loaded from: a lazy page leaves the real one beside a placeholder, and a set of candidates offers several.
    fn address(&self, node: usize) -> Option<String> {
        let kept = |value: &str| !value.is_empty() && !value.starts_with("data:");
        if let Some(src) = self.dom.attr(node, "src")
            && kept(src)
        {
            return Some(src.to_string());
        }
        for key in ["data-src", "data-lazy-src", "data-original"] {
            if let Some(value) = self.dom.attr(node, key)
                && kept(value)
            {
                return Some(value.to_string());
            }
        }
        for key in ["data-srcset", "srcset"] {
            if let Some(value) = self.dom.attr(node, key)
                && let Some(best) = sharpest(value)
            {
                return Some(best);
            }
        }
        None
    }

    // An address as the page would follow it rather than as it was written.
    fn absolute(&self, raw: &str) -> String {
        let raw = raw.trim();
        if raw.is_empty() || raw.starts_with('#') {
            return raw.to_string();
        }
        match self.base {
            Some(base) => url::resolve(base, raw),
            None => raw.to_string(),
        }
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

// A fence longer than any run of backticks in the content, so a block cannot close itself early.
fn fence(content: &str) -> String {
    let mut longest = 0;
    let mut run = 0;
    for character in content.chars() {
        if character == '`' {
            run += 1;
            longest = longest.max(run);
            continue;
        }
        run = 0;
    }
    "`".repeat((longest + 1).max(3))
}

// The sharpest candidate a set names: the widest, or the densest when the set measures density, because one place holds one image.
fn sharpest(value: &str) -> Option<String> {
    let mut widest: Option<(String, f64)> = None;
    let mut densest: Option<(String, f64)> = None;
    for (url, descriptor) in candidates(value) {
        if url.starts_with("data:") {
            continue;
        }
        let measured = descriptor.map(|raw| {
            let width = raw.strip_suffix('w');
            let scored = width.or_else(|| raw.strip_suffix('x'))?;
            scored
                .parse::<f64>()
                .ok()
                .map(|score| (width.is_some(), score))
        });
        let (width, score) = match measured {
            Some(Some(measured)) => measured,
            Some(None) => continue,
            None => (false, 1.0),
        };
        let spot = match width {
            true => &mut widest,
            false => &mut densest,
        };
        if spot.as_ref().is_none_or(|(_, best)| score > *best) {
            *spot = Some((url.to_string(), score));
        }
    }
    widest.or(densest).map(|(url, _)| url)
}

// The candidates of a set, each an address and the descriptor that follows it: an address runs to the next space and no further, so a comma inside it belongs to it, while a comma it ends with separates it from the next.
fn candidates(value: &str) -> Vec<(&str, Option<&str>)> {
    let bytes = value.as_bytes();
    let mut out = Vec::new();
    let mut at = 0usize;
    while at < bytes.len() {
        while at < bytes.len() && (bytes[at].is_ascii_whitespace() || bytes[at] == b',') {
            at += 1;
        }
        let start = at;
        while at < bytes.len() && !bytes[at].is_ascii_whitespace() {
            at += 1;
        }
        let mut url = &value[start..at];
        while let Some(shorter) = url.strip_suffix(',') {
            url = shorter;
        }
        if url.is_empty() {
            continue;
        }
        while at < bytes.len() && bytes[at].is_ascii_whitespace() {
            at += 1;
        }
        let start = at;
        while at < bytes.len() && bytes[at] != b',' {
            at += 1;
        }
        let descriptor = value[start..at].trim();
        out.push((url, (!descriptor.is_empty()).then_some(descriptor)));
    }
    out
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
    let trimmed = out.trim_end();
    if trimmed.is_empty() {
        String::new()
    } else {
        format!("{trimmed}\n")
    }
}
