// final: the draft a subagent leaves behind, prefixing the reused forms.

use super::super::super::row::Row;
use super::{
    Args, Body, Section, State, ToolBlock, ToolOutcome, ToolRenderer, body, edit, error_under,
    failed_section, file, head,
};

// The one-line form; only `submit` has one.
pub(crate) fn inline(args: &Args<'_>, result: Option<ToolOutcome<'_>>) -> Option<Vec<Row>> {
    if args.op() != "submit" {
        return None;
    }
    let mut out = vec![Row::line(head(State::of(result), "Submit"))];
    out.extend(error_under(result));
    Some(out)
}

pub(crate) struct Draft;

impl ToolRenderer for Draft {
    fn label(&self, b: &ToolBlock<'_>) -> Option<String> {
        let op = b.args.op();
        let mut chars = op.chars();
        let first = chars.next()?.to_uppercase().to_string();
        Some(format!("Final-{first}{}", chars.as_str()))
    }

    fn call_body(&self, b: &ToolBlock<'_>) -> Vec<Row> {
        match b.args.op().as_str() {
            "write" => file::write_preview(b),
            "edit" => edit::Edit.call_body(&ToolBlock { result: None, ..*b }),
            _ => Vec::new(),
        }
    }

    fn result_sections(&self, b: &ToolBlock<'_>, o: ToolOutcome<'_>) -> Vec<Section> {
        let op = b.args.op();
        if op == "edit" {
            return edit::Edit.result_sections(b, o);
        }
        if let Some(failed) = failed_section(&o) {
            return failed;
        }
        match op.as_str() {
            "read" => Section::one(file::read_body(o, b.syntax)),
            _ => Section::one(body(o.text, Body::Out)),
        }
    }
}
