// arXiv preprints: the Atom feed one query answers, one entry per paper.

use std::sync::Arc;

use anyhow::{Result, anyhow};
use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};

use super::super::http;
use super::hit::TextHit;
use crate::platform::entities::decode;
use crate::platform::stop::Stop;
use crate::platform::url::encode_query;

pub(super) const NAME: &str = "HTTP:arxiv";

const SEARCH: &str = "https://export.arxiv.org/api/query";
// The feed answers this many entries per call at most; a larger ask is trimmed here rather than by the host.
const BATCH: usize = 100;

pub(super) struct Arxiv;

impl super::dispatch::Source for Arxiv {
    fn name(&self) -> &'static str {
        NAME
    }

    fn search(&self, query: &str, limit: usize, stop: &Arc<Stop>) -> Result<Vec<TextHit>> {
        let want = limit.min(BATCH);
        let url = format!(
            "{SEARCH}?search_query={}&start=0&max_results={want}&sortBy=relevance",
            terms(query)
        );
        let xml = http::get(&url, stop)?;
        parse(&xml)
    }
}

// A plain query becomes one term per word; one already written in arXiv's own syntax is passed through as it stands.
fn terms(query: &str) -> String {
    if query.contains(':') || query.contains(" AND ") || query.contains(" OR ") {
        return literal(query);
    }
    let words: Vec<String> = query
        .split_whitespace()
        .map(|word| format!("all:{}", encode_query(word)))
        .collect();
    if words.is_empty() {
        encode_query(query)
    } else {
        words.join("+AND+")
    }
}

// A query kept as written: only the characters that would end a parameter are escaped, so the syntax's own `:` survives.
fn literal(query: &str) -> String {
    query
        .chars()
        .map(|c| match c {
            '&' => "%26".to_string(),
            '#' => "%23".to_string(),
            '%' => "%25".to_string(),
            '+' => "%2B".to_string(),
            ' ' => "+".to_string(),
            other => other.to_string(),
        })
        .collect()
}

#[derive(Clone, Copy)]
enum Field {
    Title,
    Summary,
}

#[derive(Default)]
struct Entry {
    title: String,
    summary: String,
    page: String,
}

fn parse(xml: &str) -> Result<Vec<TextHit>> {
    let mut reader = Reader::from_str(xml);
    let mut hits = Vec::new();
    let mut entry = Entry::default();
    let mut open: Option<Field> = None;
    loop {
        match reader.read_event() {
            Ok(Event::Start(tag)) => match tag.local_name().as_ref() {
                "entry" => entry = Entry::default(),
                "title" => open = Some(Field::Title),
                "summary" => open = Some(Field::Summary),
                "link" => destination(&tag, &mut entry),
                _ => {}
            },
            // The feed closes each link on itself, so the address arrives with no end event behind it.
            Ok(Event::Empty(tag)) => {
                if tag.local_name().as_ref() == "link" {
                    destination(&tag, &mut entry);
                }
            }
            Ok(Event::End(tag)) => match tag.local_name().as_ref() {
                "entry" => {
                    if !entry.page.is_empty() {
                        let page = entry.page.clone();
                        hits.push(TextHit::new(&entry.title, page, &entry.summary));
                    }
                }
                "title" | "summary" => open = None,
                _ => {}
            },
            // A reference such as `&amp;` arrives as its own event, so it is read as the character it names.
            Ok(Event::GeneralRef(reference)) => {
                let named = reference.as_ref();
                let text = decode(&format!("&{named};"));
                append(&mut entry, open, &text);
            }
            Ok(Event::Text(text)) => {
                let text = text.xml10_content();
                append(&mut entry, open, &text);
            }
            // A feed may wrap a title in a CDATA section, whose text arrives as its own event.
            Ok(Event::CData(text)) => {
                let text = text.xml10_content();
                append(&mut entry, open, &text);
            }
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(e) => return Err(anyhow!("bad Atom from arXiv: {e}")),
        }
    }
    Ok(hits)
}

// One run of text added to whichever field is being read; a run that stands between fields is dropped.
fn append(entry: &mut Entry, open: Option<Field>, text: &str) {
    match open {
        Some(Field::Title) => entry.title.push_str(text),
        Some(Field::Summary) => entry.summary.push_str(text),
        None => {}
    }
}

// The address of the paper's abstract page: the link the feed marks as its alternate form.
fn destination(tag: &BytesStart<'_>, entry: &mut Entry) {
    if let Some(found) = alternate(tag) {
        entry.page = found;
    }
}

fn alternate(tag: &BytesStart<'_>) -> Option<String> {
    let mut href = None;
    let mut alternate = false;
    for attr in tag.attributes().flatten() {
        match attr.key.as_ref() {
            "href" => href = Some(attr.value.into_owned()),
            "rel" => alternate = attr.value == "alternate",
            _ => {}
        }
    }
    href.filter(|_| alternate)
}
