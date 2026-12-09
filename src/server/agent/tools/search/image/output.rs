// What an image search prints: the source, its count, and one block per picture.

use super::hit::ImageHit;

pub(super) fn render(source: &str, hits: &[ImageHit]) -> String {
    if hits.is_empty() {
        return format!("{source}: no images\n");
    }
    let mut out = format!("{source}: {} images\n", hits.len());
    for (i, hit) in hits.iter().enumerate() {
        let caption = if hit.caption.is_empty() {
            "(no caption)"
        } else {
            &hit.caption
        };
        out.push_str(&format!("\n{}. {caption}\n", i + 1));
        out.push_str(&format!("   image: {}\n", hit.image_url));
        out.push_str(&format!("   page: {}\n", hit.source_url));
        out.push_str(&format!("   source: {}\n", hit.provider));
    }
    out
}
