// A provider's own request headers: the fixed text and reserved words one line's value carries.

use std::time::{SystemTime, UNIX_EPOCH};

use serde_yaml::Value as Yaml;

use super::super::notice::{ConfigNotice, warn, warn_args};

// How long a reserved word's value lives; its scope is the name's tail.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scale {
    // The whole session; minted again when its model changes.
    Session,

    // One context window; minted again after a compaction.
    Compact,

    // One round of conversation; kept across that round's retries.
    Request,

    // One attempt, retries included.
    Onetime,
}

impl Scale {
    pub fn parse(raw: &str) -> Option<Self> {
        Some(match raw {
            "session" => Self::Session,
            "compact" => Self::Compact,
            "request" => Self::Request,
            "onetime" => Self::Onetime,
            _ => return None,
        })
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Session => "session",
            Self::Compact => "compact",
            Self::Request => "request",
            Self::Onetime => "onetime",
        }
    }
}

// One piece of a header's value: fixed text as written, or a reserved word a request fills in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Part {
    // Sent verbatim.
    Literal(String),

    // A uuid-shaped token: 32 lowercase hex digits.
    Uuid(Scale),

    // A standard hyphenated lowercase UUID v4.
    UuidV4(Scale),

    // A fixed length of decimal digits.
    Random(Scale, usize),

    // A fixed length of lowercase hex digits.
    Hex(Scale, usize),

    // Unix epoch seconds.
    Timestamp(Scale),

    // Unix epoch milliseconds.
    TimestampMs(Scale),
}

// The longest run a `random` or `hex` word may ask for.
const WIDTH_MAX: usize = 64;

impl Part {
    // The scale and cache key this part lives on, so two headers writing the same word share one value; fixed text lives nowhere.
    pub fn key(&self) -> Option<(Scale, String)> {
        match self {
            Self::Literal(_) => None,
            Self::Uuid(scale) => Some((*scale, format!("uuid:{}", scale.as_str()))),
            Self::UuidV4(scale) => Some((*scale, format!("uuid4:{}", scale.as_str()))),
            Self::Random(scale, digits) => {
                Some((*scale, format!("random{digits}:{}", scale.as_str())))
            }
            Self::Hex(scale, digits) => Some((*scale, format!("hex{digits}:{}", scale.as_str()))),
            Self::Timestamp(scale) => Some((*scale, format!("timestamp:{}", scale.as_str()))),
            Self::TimestampMs(scale) => Some((*scale, format!("timestamp_ms:{}", scale.as_str()))),
        }
    }

    // A fresh value; only a reserved word has one.
    pub fn mint(&self) -> String {
        match self {
            Self::Literal(text) => text.clone(),
            Self::Uuid(_) => crate::platform::entropy::hex(32),
            Self::UuidV4(_) => crate::platform::entropy::uuidv4(),
            Self::Random(_, digits) => crate::platform::entropy::digits(*digits),
            Self::Hex(_, digits) => crate::platform::entropy::hex(*digits),
            Self::Timestamp(_) => SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|elapsed| elapsed.as_secs())
                .unwrap_or(0)
                .to_string(),
            Self::TimestampMs(_) => SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|elapsed| elapsed.as_millis())
                .unwrap_or(0)
                .to_string(),
        }
    }
}

// One line the provider's requests carry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    pub name: String,
    pub value: Vec<Part>,
}

// Parse `<digits>_<scale>` for fixed-width random/hex words.
fn sized(
    rest: &str,
    err: &'static str,
    build: impl FnOnce(Scale, usize) -> Part,
) -> Option<Result<Part, Option<&'static str>>> {
    let taken = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let (count, tail) = rest.split_at(taken);
    let scale = tail.strip_prefix('_').and_then(Scale::parse)?;
    Some(match count.parse::<usize>() {
        Ok(digits) if (1..=WIDTH_MAX).contains(&digits) => Ok(build(scale, digits)),
        _ => Err(Some(err)),
    })
}

// One name as a reserved word: `Ok` a word, `Err(None)` not a word, `Err(Some(problem))` a word whose number is out of range.
fn word(name: &str) -> Result<Part, Option<&'static str>> {
    if let Some(scale) = name.strip_prefix("uuid_").and_then(Scale::parse) {
        return Ok(Part::Uuid(scale));
    }
    if let Some(scale) = name.strip_prefix("uuid4_").and_then(Scale::parse) {
        return Ok(Part::UuidV4(scale));
    }
    if let Some(scale) = name.strip_prefix("timestamp_ms_").and_then(Scale::parse) {
        return Ok(Part::TimestampMs(scale));
    }
    if let Some(scale) = name.strip_prefix("timestamp_").and_then(Scale::parse) {
        return Ok(Part::Timestamp(scale));
    }
    if let Some(rest) = name.strip_prefix("random")
        && let Some(parsed) = sized(rest, "config_header_random_digits", Part::Random)
    {
        return parsed;
    }
    if let Some(rest) = name.strip_prefix("hex")
        && let Some(parsed) = sized(rest, "config_header_hex_digits", Part::Hex)
    {
        return parsed;
    }
    Err(None)
}

// Read one written value into its parts: `{{word}}` fills a word in place, a value that is one bare word is that word, and all other text goes out as written.
fn parts(text: &str) -> Result<Vec<Part>, &'static str> {
    if !text.contains("{{") && !text.contains("}}") {
        return Ok(match word(text) {
            Ok(part) => vec![part],
            Err(None) => vec![Part::Literal(text.to_string())],
            Err(Some(problem)) => return Err(problem),
        });
    }
    let mut out: Vec<Part> = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.find("{{") {
        let head = &rest[..open];
        if !head.is_empty() {
            out.push(Part::Literal(head.to_string()));
        }
        let after = &rest[open + 2..];
        let Some(close) = after.find("}}") else {
            return Err("config_header_brace_bad");
        };
        match word(&after[..close]) {
            Ok(part) => out.push(part),
            Err(Some(problem)) => return Err(problem),
            Err(None) => return Err("config_header_word_bad"),
        }
        rest = &after[close + 2..];
    }
    if !rest.is_empty() {
        out.push(Part::Literal(rest.to_string()));
    }
    Ok(out)
}

// The `custom_headers` list: one single-pair mapping per header, kept in the order it was written.
pub(super) fn custom(
    raw: Option<&Yaml>,
    base: &str,
    file: &str,
    notices: &mut Vec<ConfigNotice>,
) -> Vec<Header> {
    let key = format!("{base}.custom_headers");
    let Some(raw) = raw.filter(|value| !value.is_null()) else {
        return Vec::new();
    };
    let Some(list) = raw.as_sequence() else {
        notices.push(warn(&key, file, "config_headers_not_list", "none"));
        return Vec::new();
    };
    let mut out = Vec::with_capacity(list.len());
    for item in list {
        let pair = item.as_mapping().filter(|map| map.len() == 1);
        let Some(pair) = pair else {
            notices.push(warn(&key, file, "config_header_not_pair", "dropped"));
            continue;
        };
        let (name, value) = pair.iter().next().expect("one pair");
        let Some(name) = name.as_str().map(str::trim).filter(|name| !name.is_empty()) else {
            notices.push(warn(&key, file, "config_header_name_not_text", "dropped"));
            continue;
        };
        if name.contains(':') || name.contains(char::is_whitespace) {
            notices.push(warn_args(
                &key,
                file,
                "config_header_name_bad",
                "dropped",
                serde_json::json!({"name": name}),
            ));
            continue;
        }
        let Some(text) = value.as_str() else {
            notices.push(warn_args(
                &key,
                file,
                "config_header_value_not_text",
                "dropped",
                serde_json::json!({"name": name}),
            ));
            continue;
        };
        match parts(text) {
            Ok(value) => out.push(Header {
                name: name.to_string(),
                value,
            }),
            Err(problem) => notices.push(warn_args(
                &key,
                file,
                problem,
                "dropped",
                serde_json::json!({"name": name}),
            )),
        }
    }
    out
}

// The `retry_statuses` list: statuses that add to the built-in `429`.
pub(super) fn retry(
    raw: Option<&Yaml>,
    base: &str,
    file: &str,
    notices: &mut Vec<ConfigNotice>,
) -> Vec<u16> {
    let key = format!("{base}.retry_statuses");
    let Some(raw) = raw.filter(|value| !value.is_null()) else {
        return Vec::new();
    };
    let Some(list) = raw.as_sequence() else {
        notices.push(warn(&key, file, "config_retry_not_list", "none"));
        return Vec::new();
    };
    let mut out: Vec<u16> = Vec::with_capacity(list.len());
    for item in list {
        match item.as_u64().and_then(|status| u16::try_from(status).ok()) {
            Some(status) if (100..600).contains(&status) => {
                if !out.contains(&status) {
                    out.push(status);
                }
            }
            _ => notices.push(warn_args(
                &key,
                file,
                "config_retry_status_bad",
                "dropped",
                serde_json::json!({"status": item}),
            )),
        }
    }
    out
}
