// PubMed records: the identifier list one query answers, then the citation each one carries.

use std::sync::Arc;

use anyhow::{Result, anyhow};

use super::super::http;
use super::hit::TextHit;
use crate::platform::stop::Stop;
use crate::platform::url::encode_query;

pub(super) const NAME: &str = "HTTP:pubmed";

const SEARCH: &str = "https://eutils.ncbi.nlm.nih.gov/entrez/eutils/esearch.fcgi";
const SUMMARY: &str = "https://eutils.ncbi.nlm.nih.gov/entrez/eutils/esummary.fcgi";
const PAGE: &str = "https://pubmed.ncbi.nlm.nih.gov";
// The records one summary call may name; a larger ask is trimmed here rather than by the host.
const BATCH: usize = 100;

pub(super) struct PubMed;

impl super::dispatch::Source for PubMed {
    fn name(&self) -> &'static str {
        NAME
    }

    fn search(&self, query: &str, limit: usize, stop: &Arc<Stop>) -> Result<Vec<TextHit>> {
        let want = limit.min(BATCH);
        let url = format!(
            "{SEARCH}?db=pubmed&term={}&retmode=json&retmax={want}&sort=relevance",
            encode_query(query)
        );
        let json = http::get_json(&url, stop)?;
        let ids: Vec<String> = json
            .pointer("/esearchresult/idlist")
            .and_then(|v| v.as_array())
            .map(|list| {
                list.iter()
                    .filter_map(|v| v.as_str())
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let url = format!("{SUMMARY}?db=pubmed&retmode=json&id={}", ids.join(","));
        let citing = http::get_json(&url, stop)?;
        let Some(result) = citing.get("result") else {
            return Err(anyhow!("pubmed summary carried no result"));
        };
        let mut hits = Vec::with_capacity(ids.len());
        for id in ids {
            let Some(record) = result.get(&id) else {
                continue;
            };
            let title = field(record, "title");
            if title.is_empty() {
                continue;
            }
            hits.push(TextHit::new(
                &title,
                format!("{PAGE}/{id}/"),
                &citation(record),
            ));
        }
        Ok(hits)
    }
}

// The citation line as a reader writes it: the journal, the date, then the first author.
fn citation(record: &serde_json::Value) -> String {
    let journal = field(record, "source");
    let date = field(record, "pubdate");
    let author = record
        .get("authors")
        .and_then(|v| v.as_array())
        .and_then(|list| list.first())
        .and_then(|first| first.get("name"))
        .and_then(|v| v.as_str())
        .unwrap_or_default();
    let mut parts: Vec<String> = Vec::new();
    if !journal.is_empty() {
        parts.push(journal);
    }
    if !date.is_empty() {
        parts.push(date);
    }
    if !author.is_empty() {
        parts.push(author.to_string());
    }
    parts.join(". ")
}

fn field(record: &serde_json::Value, key: &str) -> String {
    record
        .get(key)
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string()
}
