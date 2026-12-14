// The loop's own configuration values.

// Values a turn runs with.
#[derive(Debug, Clone, Default)]
pub struct Settings {
    pub max_tool_rounds: Option<usize>,
    pub scrooge: bool,
}
