// One row of the statusline: the deco table, the width engine, the theme.

mod deco;
mod layout;
mod theme;

pub use layout::StatusLine;
pub use theme::StatusTheme;
