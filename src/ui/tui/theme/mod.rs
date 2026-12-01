// Colors: one shared accent, one fixed palette, one syntax palette.

mod accent;
mod palette;

pub mod fixed;
pub mod syntax;

pub use accent::Accent;
pub use palette::Palette;
pub use syntax::Syntax;
