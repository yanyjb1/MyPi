// The key table: every setting's name, kind, default and comment.

mod macros;
mod table;
mod types;

pub(crate) use macros::keys;
pub use table::{config_keys, is_config_key, is_config_prefix, lookup, template};
pub use types::{BoolOrInt, ConfigValue, DefaultValue, Key, Kind, TypedKey, Value};
