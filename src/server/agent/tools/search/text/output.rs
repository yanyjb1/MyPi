// What a text search prints: the source, its count, and one numbered entry per result.

use super::hit::TextHit;

pub(super) fn render(source: &str, hits: &[TextHit]) -> String {
    render_with_note(source, hits, None)
}

pub(super) fn render_with_note(source: &str, hits: &[TextHit], note: Option<&str>) -> String {
    let suffix = note
        .filter(|text| !text.is_empty())
        .map(|text| format!(" ({text})"))
        .unwrap_or_default();
    if hits.is_empty() {
        return format!("{source}: no results{suffix}\n");
    }
    let mut out = format!("{source}: {} results{suffix}\n", hits.len());
    for (i, hit) in hits.iter().enumerate() {
        let tag = if hit.via.is_empty() {
            String::new()
        } else {
            format!(" [{}]", hit.via.join(", "))
        };
        out.push_str(&format!(
            "\n{}. {}{tag}\n   {}\n",
            i + 1,
            hit.title,
            hit.url
        ));
        if !hit.snippet.is_empty() {
            out.push_str(&format!("   {}\n", hit.snippet));
        }
    }
    out
}
