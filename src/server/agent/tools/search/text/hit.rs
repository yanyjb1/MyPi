// One text result: the words it carries, where it leads, and the line under it.

use super::super::clean;

// A heading longer than this is cut: a source's title can carry a page of prose, and the model needs a line.
const TITLE_MAX: usize = 200;
// A snippet is a sentence or two; past this it is the page, not the answer.
const SNIPPET_MAX: usize = 400;

#[derive(Debug, Clone)]
pub(super) struct TextHit {
    pub title: String,
    pub url: String,
    pub snippet: String,
    // Populated by aggregated searches to show which sources returned this URL.
    pub via: Vec<&'static str>,
}

impl TextHit {
    pub(super) fn new(title: &str, url: impl Into<String>, snippet: &str) -> Self {
        Self {
            title: clean::plain(title, TITLE_MAX),
            url: url.into(),
            snippet: clean::plain(snippet, SNIPPET_MAX),
            via: Vec::new(),
        }
    }
}
