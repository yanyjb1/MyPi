// What painting needs besides the block itself.

use crate::ui::tui::lang::Lang;
use crate::ui::tui::theme::Syntax;

pub struct Opts<'a> {
    pub thinking: bool,
    pub tool: bool,
    pub placeholder: &'a str,
    pub cwd: &'a str,
    pub fold: usize,
    pub lang: Lang,
    pub syntax: &'a Syntax,
}
