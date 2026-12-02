// The answer a search prints: the provider, the page range, the count and a numbered list.

use super::hit::Hit;

pub(super) fn render(name: &str, pages: u32, hits: &[Hit], cut: bool) -> String {
    let mut out = match pages {
        0 => format!("{name}: no results\n"),
        1 => format!("{name}: page 1, {} results\n", hits.len()),
        n => format!("{name}: pages 1-{n}, {} results\n", hits.len()),
    };
    if cut {
        out.push_str("the walk was cut short: the results below are the pages already read\n");
    }
    for (i, hit) in hits.iter().enumerate() {
        out.push_str(&format!("\n{}. {}\n   {}\n", i + 1, hit.title, hit.url));
        if !hit.snippet.is_empty() {
            out.push_str(&format!("   {}\n", hit.snippet));
        }
    }
    out
}
