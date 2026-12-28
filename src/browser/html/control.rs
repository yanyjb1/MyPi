// The page-side half of a read: apply a site rule once, answer the kept HTML and the controls in it.

use anyhow::{Context as _, Result};
use serde_json::Value;

use crate::browser::artifact;
use crate::platform::html::{CHROME, DROP};
use crate::server::config::rules::Part;

// Up to this many controls an answer shows inline; past it every one goes to a file.
const INLINE: usize = 10;

// The page-side scan: a function of the regions and the global filter, called with both.
const SCAN: &str = include_str!("control.js");

// One control, as the page answers for it: the tag the model clicks and where it is.
struct Control {
    select: String,
    kind: String,
    name: String,
}

impl Control {
    // One line, the same one inline and in the file the rest go to.
    fn line(&self) -> String {
        if self.name.is_empty() {
            format!("<{}>: `{}`\n", self.kind, self.select)
        } else {
            format!("{} <{}>: `{}`\n", self.name, self.kind, self.select)
        }
    }
}

// What the page holds once the rule has been applied, and what it offers.
pub(crate) struct Scan {
    // Trimmed length of the kept regions' rendered text.
    pub(crate) text: usize,

    // The kept regions as HTML, every drop removed.
    pub(crate) html: String,
    controls: Vec<Control>,
}

impl Scan {
    // The section appended to the answer, nothing when no control survives; the rest go to a file.
    pub(crate) fn section(&self, site: &str) -> Result<String> {
        if self.controls.is_empty() {
            return Ok(String::new());
        }
        let mut out = String::from("\n## operable\n\n");
        if self.controls.len() <= INLINE {
            for control in &self.controls {
                out.push_str(&control.line());
            }
            return Ok(out);
        }
        let body: String = self.controls.iter().map(Control::line).collect();
        let path = artifact::save(site, "md", body.as_bytes())?;
        out.push_str(&format!(
            "\n{} controls: {}\n",
            self.controls.len(),
            path.display()
        ));
        Ok(out)
    }
    // The standalone operable read: every control inline, never folded to a file, since the caller asked for the whole list.
    pub(crate) fn operable(&self) -> String {
        if self.controls.is_empty() {
            return "no operable controls".to_string();
        }
        let mut out = String::from("## operable\n\n");
        for control in &self.controls {
            out.push_str(&control.line());
        }
        out
    }
}

// The scan expression. `regions` are the kept regions with their drops; empty reads the whole body.
pub(crate) fn expression(regions: &[Part]) -> String {
    let scope: Vec<serde_json::Value> = regions
        .iter()
        .map(|part| {
            serde_json::json!({
                "selector": part.selector(),
                "drop": part.drops(),
                "plain": part.plaintify(),
            })
        })
        .collect();
    let scope = serde_json::to_string(&scope).expect("a rule's regions always serialize");
    let filter = serde_json::json!({"tags": DROP, "classes": CHROME}).to_string();
    let scan = SCAN.trim_end().trim_end_matches(';');
    format!("({scan})({scope}, {filter})")
}

// Read the answer: the kept HTML, how much text it holds, and which controls it offers.
pub(crate) fn scan(answered: &str) -> anyhow::Result<Scan> {
    let value: Value = serde_json::from_str(answered).context("page scan")?;
    let number = |key: &str| value.get(key).and_then(Value::as_u64).unwrap_or(0) as usize;
    let text = |key: &str| {
        value
            .get(key)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string()
    };
    let field = |item: &Value, key: &str| {
        item.get(key)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string()
    };
    let controls: Vec<Control> = value
        .get("items")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .map(|item| Control {
                    select: field(item, "select"),
                    kind: field(item, "kind"),
                    name: field(item, "name"),
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(Scan {
        text: number("text"),
        html: text("html"),
        controls,
    })
}
