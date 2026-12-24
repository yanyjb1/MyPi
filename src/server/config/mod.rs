// Configuration: the key table, the two files, profiles, and the values they carry.

pub mod aliases;
pub mod builtin;
pub mod paths;
pub mod profile;
#[cfg(feature = "browser")]
pub mod rules;
pub mod themes;

mod load;
mod model;
mod notice;
mod registry;
mod schema;
mod write;

pub use aliases::split as split_alias;
pub use load::Config;
pub use model::{
    Cost, Currency, Effort, Header, ModelEntry, ModelsConfig, Part, ProtocolError, ProtocolId,
    Provider, ResolvedModel, Sampling, Scale,
};
pub use notice::ConfigNotice;
pub use profile::{DEFAULT_PROFILE, ResolvedProfile};
pub use registry::{BoolOrInt, ConfigValue, DefaultValue, Key, Kind, TypedKey, Value, template};
pub use schema::*;