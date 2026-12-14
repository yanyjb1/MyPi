// The lines one attempt carries: the built-in ones, the protocol's own, then the provider's, in the order written.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use crate::server::config::{Header, Part, Scale};

// What a session keeps: the words that live longer than one round.
pub struct Session {
    values: Mutex<BTreeMap<String, String>>,
}

impl Session {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            values: Mutex::new(BTreeMap::new()),
        })
    }

    // A model change opens a new session: nothing minted survives it.
    pub fn renew_session(&self) {
        self.drop_scales(|_| true);
    }

    // A compaction opens a new context window; the session's own words stay.
    pub fn renew_compact(&self) {
        self.drop_scales(|scale| scale == Scale::Compact);
    }

    fn drop_scales(&self, drop: impl Fn(Scale) -> bool) {
        let mut values = self.values.lock().unwrap_or_else(|e| e.into_inner());
        values.retain(|key, _| {
            let scale = key.rsplit(':').next().and_then(Scale::parse);
            !scale.is_some_and(&drop)
        });
    }

    fn get_or_mint(&self, key: String, mint: impl FnOnce() -> String) -> String {
        self.values
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .entry(key)
            .or_insert_with(mint)
            .clone()
    }
}

// One round of conversation: its own words hold across that round's retries and die with it.
pub struct Round<'a> {
    session: &'a Session,
    request: BTreeMap<String, String>,
}

impl<'a> Round<'a> {
    pub fn new(session: &'a Session) -> Self {
        Self {
            session,
            request: BTreeMap::new(),
        }
    }

    // One attempt's head. A custom line takes its name off the built-in and protocol lines and lands at its own place; the list keeps its own duplicates, and an empty value drops the header whole.
    pub fn lines(&mut self, own: &[(String, String)], custom: &[Header]) -> Vec<(String, String)> {
        let mut out = defaults();
        out.extend_from_slice(own);
        for header in custom {
            out.retain(|(name, _)| !name.eq_ignore_ascii_case(&header.name));
        }
        for header in custom {
            let value = self.render(&header.value);
            if !value.is_empty() {
                out.push((header.name.clone(), value));
            }
        }
        out
    }

    // One value: its parts joined, fixed text as written and each reserved word minted on its scale.
    fn render(&mut self, parts: &[Part]) -> String {
        let mut out = String::new();
        for part in parts {
            out.push_str(&self.value_of(part));
        }
        out
    }

    // One part's value: the session's for two scales, this round's for one, and fresh for every attempt on the last.
    fn value_of(&mut self, part: &Part) -> String {
        let Some((scale, key)) = part.key() else {
            return part.mint();
        };
        match scale {
            Scale::Session | Scale::Compact => self.session.get_or_mint(key, || part.mint()),
            Scale::Request => self
                .request
                .entry(key)
                .or_insert_with(|| part.mint())
                .clone(),
            Scale::Onetime => part.mint(),
        }
    }
}

// The two lines every request carries, before anything the provider adds.
fn defaults() -> Vec<(String, String)> {
    vec![
        (
            "User-Agent".to_string(),
            format!("mypi/{}", env!("CARGO_PKG_VERSION")),
        ),
        ("Accept".to_string(), "application/json".to_string()),
    ]
}
