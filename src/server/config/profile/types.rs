//! Profile types.

/// The profile a session opens with when it names none. Its folder in the built-in tree is the name.
pub const DEFAULT_PROFILE: &str = "default";

/// Whether the binary carries a prompt for this name: every folder under the tree's `profiles/` is
/// one profile, so the tree is the list and nothing here repeats it.
pub fn builtin(name: &str) -> bool {
    super::super::builtin::profiles().any(|held| held == name)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedProfile {
    pub system: String,
    pub tools: Option<Vec<String>>,
    pub compact_instruction: String,
}
