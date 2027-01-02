// Display text: the display language, and the server's own words.

use serde_json::Value;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Lang {
    #[default]
    En,
    Zh,
}

impl Lang {
    // The configuration key that answers the display language.
    pub const KEY: &str = "config.ui.lang";

    // The config's spelling, `en` or `zh`; anything else leaves the choice alone.
    pub fn parse(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "en" => Some(Self::En),
            "zh" => Some(Self::Zh),
            _ => None,
        }
    }

    // The config's own spelling, which i18n's tables are keyed by.
    pub const fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Zh => "zh",
        }
    }
}

// The sentence inside an error payload; `None` when the answer carries no error.
pub fn refused(lang: Lang, payload: &Value) -> Option<String> {
    payload.get("error").map(|error| sentence(lang, error))
}

// One text value: a key rendered through i18n, or an upstream body passed through.
pub fn sentence(lang: Lang, value: &Value) -> String {
    match value.get("key").and_then(Value::as_str) {
        Some(key) => {
            let args = value.get("args").cloned().unwrap_or(Value::Null);
            crate::i18n::render(lang.code(), key, &args)
        }
        None => value
            .get("text")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
    }
}
