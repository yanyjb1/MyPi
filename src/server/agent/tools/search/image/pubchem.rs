// PubChem 2D structures: one drawing per compound the query names.

use anyhow::Result;
use serde_json::Value;

use super::super::http;
use super::dispatch::Ctx;
use super::hit::ImageHit;
use crate::platform::url::encode_query;

pub(super) const NAME: &str = "IMAGE:pubchem";

const PUG: &str = "https://pubchem.ncbi.nlm.nih.gov/rest/pug";
const PAGE: &str = "https://pubchem.ncbi.nlm.nih.gov/compound";
// Wide enough to read a structure's labels; the drawing is redrawn at this size rather than scaled.
const DRAWING: &str = "500x500";

pub(super) struct PubChem;

impl super::dispatch::Source for PubChem {
    fn name(&self) -> &'static str {
        NAME
    }

    fn images(&self, query: &str, limit: usize, ctx: &Ctx) -> Result<Vec<ImageHit>> {
        let url = format!(
            "{PUG}/compound/name/{}/property/Title,IUPACName,MolecularFormula/JSON",
            encode_query(query)
        );
        // A query naming no compound answers HTTP 404, which is an empty answer rather than a failure.
        let json = match http::get_json(&url, ctx.stop()) {
            Ok(json) => json,
            Err(e) if e.to_string().contains("HTTP 404") => return Ok(Vec::new()),
            Err(e) => return Err(e),
        };
        let mut hits = Vec::new();
        for row in json
            .pointer("/PropertyTable/Properties")
            .and_then(|v| v.as_array())
            .into_iter()
            .flatten()
        {
            if hits.len() >= limit {
                break;
            }
            let Some(cid) = row.get("CID").and_then(|v| v.as_u64()) else {
                continue;
            };
            hits.push(ImageHit::new(
                caption(row),
                format!("{PUG}/compound/cid/{cid}/PNG?record_type=2d&image_size={DRAWING}"),
                format!("{PAGE}/{cid}"),
                "pubchem",
            ));
        }
        Ok(hits)
    }
}

// The compound's name, with its formula when the record states one.
fn caption(row: &Value) -> String {
    let field = |key: &str| {
        row.get(key)
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
    };
    let title = field("Title")
        .or_else(|| field("IUPACName"))
        .unwrap_or_default();
    match field("MolecularFormula") {
        Some(formula) => format!("{title} ({formula})"),
        None => title.to_string(),
    }
}
