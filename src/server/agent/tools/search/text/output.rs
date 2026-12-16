// What a text search prints: the source, its count, and one numbered entry per result.

use super::hit::TextHit;

pub(super) fn render(source: &str, hits: &[TextHit]) -> String {
    if hits.is_empty() {
        return format!("{source}: no results\n");
    }
    let mut out = format!("{source}: {} results\n", hits.len());
    for (i, hit) in hits.iter().enumerate() {
        out.push_str(&format!("\n{}. {}\n   {}\n", i + 1, hit.title, hit.url));
        if !hit.snippet.is_empty() {
            out.push_str(&format!("   {}\n", hit.snippet));
        }
    }
    out
}
