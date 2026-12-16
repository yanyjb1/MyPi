// Europe PMC figures: the captioned pictures inside open-access papers, found through its search and full-text API.

use std::collections::HashMap;
use std::sync::LazyLock;

use anyhow::Result;
use regex::Regex;

use super::super::http;
use super::dispatch::Ctx;
use super::hit::ImageHit;
use crate::platform::url::encode_query;

pub(super) const NAME: &str = "IMAGE:europe_pmc";

const SEARCH: &str = "https://www.ebi.ac.uk/europepmc/webservices/rest/search";
const REST: &str = "https://www.ebi.ac.uk/europepmc/webservices/rest";
const PAPER: &str = "https://pmc.ncbi.nlm.nih.gov/articles";
// The most relevant open-access papers read per query; each costs a full-text fetch and a page fetch.
const TOP_PAPERS: usize = 3;

static FIG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)<fig\b[^>]*>.*?</fig>").unwrap());
static CAPTION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?s)<caption\b[^>]*>(.*?)</caption>").unwrap());
static LABEL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?s)<label\b[^>]*>(.*?)</label>").unwrap());
static GRAPHIC: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"<graphic\b[^>]*xlink:href="([^"]+)""#).unwrap());
// The CDN addresses a paper's page carries: the only place a figure file maps to a fetchable link.
static BLOB: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"https://cdn\.ncbi\.nlm\.nih\.gov/pmc/blobs/[^"'\s]+"#).unwrap());

pub(super) struct EuropePmc;

impl super::dispatch::Source for EuropePmc {
    fn name(&self) -> &'static str {
        NAME
    }

    fn images(&self, query: &str, limit: usize, ctx: &Ctx) -> Result<Vec<ImageHit>> {
        let pmcids = search(query, ctx)?;
        let mut hits = Vec::new();
        for pmcid in pmcids {
            if hits.len() >= limit {
                break;
            }
            // One paper failing to open or parse is skipped; the next still answers.
            let Ok(xml) = http::get(&format!("{REST}/{pmcid}/fullTextXML"), ctx.stop()) else {
                continue;
            };
            let figures = figures(&xml);
            if figures.is_empty() {
                continue;
            }
            let Ok(page) = http::get(&format!("{PAPER}/{pmcid}/"), ctx.stop()) else {
                continue;
            };
            let blobs = bind(&page);
            for (filename, caption) in figures {
                if hits.len() >= limit {
                    break;
                }
                let Some(url) = blobs.get(&filename) else {
                    continue;
                };
                hits.push(ImageHit::new(
                    caption,
                    url.clone(),
                    format!("{PAPER}/{pmcid}/"),
                    "europe_pmc",
                ));
            }
        }
        Ok(hits)
    }
}

// The pmcids of the most relevant open-access papers, in order.
fn search(query: &str, ctx: &Ctx) -> Result<Vec<String>> {
    let scoped = format!("{query} AND OPEN_ACCESS:y");
    let url = format!(
        "{SEARCH}?query={}&format=json&pageSize={TOP_PAPERS}&resultType=lite",
        encode_query(&scoped)
    );
    let json = http::get_json(&url, ctx.stop())?;
    let mut ids = Vec::new();
    if let Some(results) = json
        .pointer("/resultList/result")
        .and_then(|v| v.as_array())
    {
        for item in results {
            if let Some(pmcid) = item.get("pmcid").and_then(|v| v.as_str())
                && pmcid.starts_with("PMC")
            {
                ids.push(pmcid.to_string());
            }
        }
    }
    Ok(ids)
}

// Each figure's filename paired with its caption: the label prefixed, the markup left for the cleaner to strip.
fn figures(xml: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for block in FIG.find_iter(xml) {
        let block = block.as_str();
        let Some(filename) = GRAPHIC.captures(block).map(|c| c[1].to_string()) else {
            continue;
        };
        // A graphic may carry a doctype path; the file is its last segment.
        let filename = filename.rsplit('/').next().unwrap_or(&filename).to_string();
        let label = LABEL
            .captures(block)
            .map(|c| c[1].trim().to_string())
            .unwrap_or_default();
        let caption = CAPTION
            .captures(block)
            .map(|c| c[1].to_string())
            .unwrap_or_default();
        let caption = if label.is_empty() {
            caption
        } else {
            format!("{label}: {caption}")
        };
        out.push((filename, caption));
    }
    out
}

// The paper page's blob addresses, keyed by the filename each one ends in.
fn bind(page: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for found in BLOB.find_iter(page) {
        let url = found.as_str().to_string();
        let name = url.rsplit('/').next().unwrap_or_default().to_string();
        map.entry(name).or_insert(url);
    }
    map
}
