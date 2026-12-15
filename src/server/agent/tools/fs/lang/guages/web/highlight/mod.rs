// The web group's own staining: HTML, CSS, and JS scanners sharing one char painter.

mod css;
mod html;
mod js;
mod painter;

pub(crate) use painter::HIGHLIGHT;
use painter::Painter;
