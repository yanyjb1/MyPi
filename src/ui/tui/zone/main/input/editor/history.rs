// Input-history browsing: readline/emacs style, up recalls older lines and a fresh edit starts over.

// Input history browser.
#[derive(Debug, Clone, Default)]
pub struct History {
    // Texts submitted in the past, newest last.
    entries: Vec<String>,
    // Index currently being browsed; `None` = not browsing (writing new content).
    index: Option<usize>,
    // Draft captured before browsing began; handed back on exit.
    draft: Option<String>,
}

impl History {
    pub fn new() -> Self {
        Self::default()
    }

    // Twenty entries in memory, oldest dropped first; never stored.
    pub const CAP: usize = 20;

    // Submit a new input, which exits browsing.
    pub fn push(&mut self, text: impl Into<String>) {
        let text = text.into();
        // Consecutive duplicates are not pushed twice, the usual readline behavior.
        if self.entries.last().map(|s| s.as_str()) != Some(text.as_str()) {
            self.entries.push(text);
            if self.entries.len() > Self::CAP {
                self.entries.remove(0);
            }
        }
        self.exit();
    }

    // Whether history is currently being browsed.
    pub fn browsing(&self) -> bool {
        self.index.is_some()
    }

    // Exit browsing without clearing the history, just resetting the cursor.
    pub fn exit(&mut self) {
        self.index = None;
        self.draft = None;
    }

    // The box was edited: leave browsing and drop the saved draft, since the user already changed it.
    pub fn on_edit(&mut self) {
        self.index = None;
        self.draft = None;
    }

    // Up: the previous entry, or `None` when there is nothing older to recall.
    pub fn previous(&mut self, current: &str) -> Option<String> {
        if self.entries.is_empty() {
            return None;
        }
        let new_index = match self.index {
            None => {
                self.draft = Some(current.to_string());
                self.entries.len() - 1
            }
            Some(0) => return None,
            Some(i) => i - 1,
        };
        self.index = Some(new_index);
        Some(self.entries[new_index].clone())
    }

    // Down: the next entry; moving past the newest exits browsing and hands the draft back.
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
