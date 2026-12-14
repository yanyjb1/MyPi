// Input-history browsing: readline/emacs style, up recalls older lines and a fresh edit starts over.

#[derive(Debug, Clone, Default)]
pub struct History {
    entries: Vec<String>,
    index: Option<usize>,
    draft: Option<String>,
}

impl History {
    pub const CAP: usize = 20;

    pub fn push(&mut self, text: impl Into<String>) {
        let text = text.into();
        if self.entries.last().map(String::as_str) != Some(text.as_str()) {
            self.entries.push(text);
            if self.entries.len() > Self::CAP {
                self.entries.remove(0);
            }
        }
        self.exit();
    }

    pub fn browsing(&self) -> bool {
        self.index.is_some()
    }

    pub fn exit(&mut self) {
        self.index = None;
        self.draft = None;
    }

    pub fn previous(&mut self, current: &str) -> Option<String> {
        if self.entries.is_empty() {
            return None;
        }
        let next = match self.index {
            None => {
                self.draft = Some(current.to_string());
                self.entries.len() - 1
            }
            Some(0) => return None,
            Some(i) => i - 1,
        };
        self.index = Some(next);
        Some(self.entries[next].clone())
    }

    pub fn next_entry(&mut self) -> Option<String> {
        let i = self.index?;
        if i + 1 < self.entries.len() {
            self.index = Some(i + 1);
            return Some(self.entries[i + 1].clone());
        }
        let draft = self.draft.take().unwrap_or_default();
        self.index = None;
        Some(draft)
    }
}
