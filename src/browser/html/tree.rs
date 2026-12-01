// An HTML document as a tree of nodes, so a page is read once and queried instead of sliced.

const VOID: [&str; 14] = [
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source",
    "track", "wbr",
];

const RAW: [&str; 5] = ["script", "style", "textarea", "title", "xmp"];

pub(crate) const BLOCKS: [&str; 30] = [
    "address",
    "article",
    "aside",
    "blockquote",
    "div",
    "dl",
    "fieldset",
    "figcaption",
    "figure",
    "footer",
    "form",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "header",
    "main",
    "nav",
    "ol",
    "p",
    "pre",
    "section",
    "table",
    "ul",
    "li",
    "td",
    "th",
    "tr",
];

const HIDDEN: [&str; 5] = ["script", "style", "noscript", "template", "svg"];

pub(crate) struct Dom {
    nodes: Vec<Node>,
    root: usize,
}

enum Node {
    Element(Element),
    Text(String),
}

struct Element {
    name: String,
    attrs: Vec<(String, String)>,
    children: Vec<usize>,
    parent: usize,
}

pub(crate) fn parse(html: &str) -> Dom {
    let mut builder = Builder {
        nodes: vec![Node::Element(Element {
            name: "#document".to_string(),
            attrs: Vec::new(),
            children: Vec::new(),
            parent: 0,
        })],
        open: vec![0],
    };
    builder.run(html);
    Dom {
        nodes: builder.nodes,
        root: 0,
    }
}

struct Builder {
    nodes: Vec<Node>,
    open: Vec<usize>,
}

impl Builder {
    fn run(&mut self, html: &str) {
        let bytes = html.as_bytes();
        let mut at = 0usize;
        while at < bytes.len() {
            if bytes[at] != b'<' {
                let start = at;
                while at < bytes.len() && bytes[at] != b'<' {
                    at += 1;
                }
                self.text(&html[start..at]);
                continue;
            }
            let rest = &html[at..];
            if rest.starts_with("<!--") {
                at = rest.find("-->").map_or(bytes.len(), |n| at + n + 3);
                continue;
            }
            if rest.starts_with("<!") || rest.starts_with("<?") {
                at = rest.find('>').map_or(bytes.len(), |n| at + n + 1);
                continue;
            }
            if rest.starts_with("</") {
                let Some(end) = tag_end(html, at + 2) else {
                    break;
                };
                self.close(&tag_name(&html[at + 2..end]));
                at = end + 1;
                continue;
            }
            let Some(end) = tag_end(html, at + 1) else {
                break;
            };
            let name = tag_name(&html[at + 1..end]);
            if name.is_empty() {
                self.text("<");
                at += 1;
                continue;
            }
            let attrs = attributes(&html[at + 1 + name.len()..end]);
            self.opened(&name, attrs, html[..end].ends_with('/'));
            at = end + 1;
            if RAW.contains(&name.as_str()) {
                let close = close_of(html, at, &name).unwrap_or(bytes.len());
                self.text(&html[at..close]);
                self.close(&name);
                at = tag_end(html, close + 2).map_or(bytes.len(), |end| end + 1);
            }
        }
    }

    fn opened(&mut self, name: &str, attrs: Vec<(String, String)>, own: bool) {
        // A source that omits a closer still reads as one tree: the elements browsers close for you close here too, so a paragraph does not swallow the section under it.
        if BLOCKS.contains(&name) {
            self.close("p");
        }
        match name {
            "li" => self.close("li"),
            "dt" | "dd" => {
                self.close("dt");
                self.close("dd");
            }
            "option" => self.close("option"),
            "tr" => {
                self.close("td");
                self.close("th");
                self.close("tr");
            }
            "td" | "th" => {
                self.close("td");
                self.close("th");
            }
            _ => {}
        }
        let parent = self.open.last().copied().unwrap_or(0);
        let node = self.nodes.len();
        self.nodes.push(Node::Element(Element {
            name: name.to_string(),
            attrs,
            children: Vec::new(),
            parent,
        }));
        if let Node::Element(element) = &mut self.nodes[parent] {
            element.children.push(node);
        }
        if !own && !VOID.contains(&name) {
            self.open.push(node);
        }
    }

    fn close(&mut self, name: &str) {
        let Some(at) = self
            .open
            .iter()
            .rposition(|&node| self.name_of(node) == Some(name))
        else {
            return;
        };
        self.open.truncate(at);
    }

    fn text(&mut self, raw: &str) {
        if raw.is_empty() {
            return;
        }
        let parent = self.open.last().copied().unwrap_or(0);
        let node = self.nodes.len();
        self.nodes.push(Node::Text(entities(raw)));
        if let Node::Element(element) = &mut self.nodes[parent] {
            element.children.push(node);
        }
    }

    fn name_of(&self, node: usize) -> Option<&str> {
        match &self.nodes[node] {
            Node::Element(element) => Some(&element.name),
            Node::Text(_) => None,
        }
    }
}

impl Dom {
    pub(crate) fn root(&self) -> usize {
        self.root
    }

    pub(crate) fn name(&self, node: usize) -> Option<&str> {
        match self.nodes.get(node)? {
            Node::Element(element) => Some(&element.name),
            Node::Text(_) => None,
        }
    }

    pub(crate) fn children(&self, node: usize) -> &[usize] {
        match self.nodes.get(node) {
            Some(Node::Element(element)) => &element.children,
            _ => &[],
        }
    }

    pub(crate) fn text(&self, node: usize) -> Option<&str> {
        match self.nodes.get(node)? {
            Node::Text(text) => Some(text),
            Node::Element(_) => None,
        }
    }

    pub(crate) fn attr(&self, node: usize, key: &str) -> Option<&str> {
        match self.nodes.get(node)? {
            Node::Element(element) => element
                .attrs
                .iter()
                .find(|(name, _)| name == key)
                .map(|(_, value)| value.as_str()),
            Node::Text(_) => None,
        }
    }

    pub(crate) fn has_class(&self, node: usize, token: &str) -> bool {
        self.attr(node, "class")
            .unwrap_or_default()
            .split_whitespace()
            .any(|class| class == token)
    }

    // Every element under this one carrying the class token, in the order they were read.
    pub(crate) fn class_all(&self, node: usize, token: &str, out: &mut Vec<usize>) {
        for &child in self.children(node) {
            if self.has_class(child, token) {
                out.push(child);
            }
            self.class_all(child, token, out);
        }
    }

    pub(crate) fn parent(&self, node: usize) -> Option<usize> {
        match self.nodes.get(node)? {
            Node::Element(element) if node != self.root => Some(element.parent),
            _ => None,
        }
    }

    // This element, then its parent, and so on up to the document.
    pub(crate) fn ancestors(&self, node: usize) -> impl Iterator<Item = usize> + '_ {
        let mut at = Some(node);
        std::iter::from_fn(move || {
            let here = at?;
            at = self.parent(here);
            Some(here)
        })
    }

    // The first element under this one whose tag name matches, self excluded.
    pub(crate) fn find(&self, node: usize, name: &str) -> Option<usize> {
        for &child in self.children(node) {
            if self.name(child) == Some(name) {
                return Some(child);
            }
            if let Some(found) = self.find(child, name) {
                return Some(found);
            }
        }
        None
    }

    // Every element under this one whose tag name matches, in the order they were read.
    pub(crate) fn tags(&self, node: usize, name: &str, out: &mut Vec<usize>) {
        for &child in self.children(node) {
            if self.name(child) == Some(name) {
                out.push(child);
            }
            self.tags(child, name, out);
        }
    }

    // The first element under this one matching a class token from the list.
    pub(crate) fn first_class(&self, node: usize, tokens: &[&str]) -> Option<usize> {
        for &child in self.children(node) {
            if tokens.iter().any(|token| self.has_class(child, token)) {
                return Some(child);
            }
            if let Some(found) = self.first_class(child, tokens) {
                return Some(found);
            }
        }
        None
    }

    // The nearest element above this one whose tag name matches, self excluded.
    pub(crate) fn up(&self, node: usize, name: &str) -> Option<usize> {
        self.ancestors(node)
            .skip(1)
            .find(|&at| self.name(at) == Some(name))
    }

    // What a reader sees: the text of the subtree, whitespace collapsed, hidden parts left out.
    pub(crate) fn text_of(&self, node: usize) -> String {
        let mut raw = String::new();
        self.gather(node, &mut raw);
        collapse(&raw)
    }

    // The subtree's text as it stood, for a block that keeps its own spacing.
    pub(crate) fn raw_text(&self, node: usize) -> String {
        let mut raw = String::new();
        self.gather(node, &mut raw);
        raw
    }

    fn gather(&self, node: usize, out: &mut String) {
        match self.nodes.get(node) {
            Some(Node::Text(text)) => {
                out.push_str(text);
                out.push(' ');
            }
            Some(Node::Element(element)) => {
                if HIDDEN.contains(&element.name.as_str()) {
                    return;
                }
                for &child in &element.children {
                    self.gather(child, out);
                }
                if BLOCKS.contains(&element.name.as_str()) {
                    out.push(' ');
                }
            }
            None => {}
        }
    }
}

// Whitespace runs become one space, except between two CJK characters, where a source's line break is layout rather than a word gap.
pub(crate) fn collapse(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut gap = false;
    for word in raw.split_whitespace() {
        if gap && !cjk(out.chars().last()) && !cjk(word.chars().next()) {
            out.push(' ');
        }
        out.push_str(word);
        gap = true;
    }
    out
}

pub(crate) fn cjk(character: Option<char>) -> bool {
    matches!(character, Some(c) if ('\u{3000}'..='\u{30ff}').contains(&c)
        || ('\u{3400}'..='\u{9fff}').contains(&c)
        || ('\u{f900}'..='\u{faff}').contains(&c)
        || ('\u{ff00}'..='\u{ffef}').contains(&c))
}

// The index of the `>` that ends a tag starting at `from`, ignoring one held inside a quote.
fn tag_end(html: &str, from: usize) -> Option<usize> {
    let bytes = html.as_bytes();
    let mut quote: Option<u8> = None;
    let mut at = from;
    while at < bytes.len() {
        match quote {
            Some(held) if bytes[at] == held => quote = None,
            Some(_) => {}
            None => match bytes[at] {
                b'"' | b'\'' => quote = Some(bytes[at]),
                b'>' => return Some(at),
                _ => {}
            },
        }
        at += 1;
    }
    None
}

fn tag_name(src: &str) -> String {
    src.trim_start()
        .chars()
        .take_while(|c| c.is_alphanumeric() || *c == '-' || *c == ':' || *c == '_')
        .collect::<String>()
        .to_ascii_lowercase()
}

fn attributes(src: &str) -> Vec<(String, String)> {
    let bytes = src.as_bytes();
    let mut out = Vec::new();
    let mut at = 0usize;
    while at < bytes.len() {
        while at < bytes.len() && bytes[at].is_ascii_whitespace() {
            at += 1;
        }
        let start = at;
        while at < bytes.len() && !bytes[at].is_ascii_whitespace() && bytes[at] != b'=' {
            at += 1;
        }
        if start == at {
            break;
        }
        let name = src[start..at].to_ascii_lowercase();
        while at < bytes.len() && bytes[at].is_ascii_whitespace() {
            at += 1;
        }
        if at < bytes.len() && bytes[at] == b'=' {
            at += 1;
            while at < bytes.len() && bytes[at].is_ascii_whitespace() {
                at += 1;
            }
            if at < bytes.len() && (bytes[at] == b'"' || bytes[at] == b'\'') {
                let quote = bytes[at];
                at += 1;
                let start = at;
                while at < bytes.len() && bytes[at] != quote {
                    at += 1;
                }
                out.push((name, entities(&src[start..at])));
                at += 1;
            } else {
                let start = at;
                while at < bytes.len() && !bytes[at].is_ascii_whitespace() {
                    at += 1;
                }
                out.push((name, entities(&src[start..at])));
            }
        } else {
            out.push((name, String::new()));
        }
    }
    out
}

// The offset of the closing tag of a raw-text element, whose content is text rather than markup.
fn close_of(html: &str, from: usize, name: &str) -> Option<usize> {
    let needle = format!("</{name}");
    let at = from + html[from..].find(&needle)?;
    let rest = html.as_bytes().get(at + needle.len()).copied();
    rest.filter(|c| *c == b'>' || c.is_ascii_whitespace())
        .map(|_| at)
}

pub(crate) fn entities(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut at = 0usize;
    while at < s.len() {
        let rest = &s[at..];
        let Some(character) = rest.chars().next() else {
            break;
        };
        if character != '&' {
            out.push(character);
            at += character.len_utf8();
            continue;
        }
        // An entity is short; anything longer is a literal ampersand.
        match rest[1..].find(';').filter(|end| *end <= 12) {
            Some(end) => match entity(&rest[1..1 + end]) {
                Some(character) => {
                    out.push(character);
                    at += end + 2;
                }
                None => {
                    out.push('&');
                    at += 1;
                }
            },
            None => {
                out.push('&');
                at += 1;
            }
        }
    }
    out
}

fn entity(name: &str) -> Option<char> {
    if let Some(hex) = name.strip_prefix("#x").or_else(|| name.strip_prefix("#X")) {
        return u32::from_str_radix(hex, 16).ok().and_then(char::from_u32);
    }
    if let Some(dec) = name.strip_prefix('#') {
        return dec.parse::<u32>().ok().and_then(char::from_u32);
    }
    Some(match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => ' ',
        "ensp" | "emsp" | "thinsp" | "zwnj" | "zwj" => ' ',
        "hellip" => '…',
        "mdash" => '—',
        "ndash" => '–',
        "lsquo" => '‘',
        "rsquo" => '’',
        "ldquo" => '“',
        "rdquo" => '”',
        "middot" => '·',
        "times" => '×',
        "copy" => '©',
        "deg" => '°',
        "laquo" => '«',
        "raquo" => '»',
        "bull" => '•',
        "trade" => '™',
        "eacute" => 'é',
        "egrave" => 'è',
        "uuml" => 'ü',
        "ouml" => 'ö',
        "auml" => 'ä',
        "szlig" => 'ß',
        "ccedil" => 'ç',
        "ntilde" => 'ñ',
        _ => return None,
    })
}
