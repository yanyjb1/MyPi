// Storage — the single holder of state: `schema`, `shape`, `decode`, `writer`, `reader`, `pool`, `delete`. Writes go through `writer`; reads go through `pool`, which lends a `reader` that owns every query and every decode.

pub(crate) mod decode;
pub(crate) mod delete;
mod path;
pub mod pool;
pub mod query;
pub mod reader;
pub mod schema;
pub mod shape;
mod tree;
pub(crate) mod write;
pub(crate) mod writer;

pub use delete::rewind::Target;
pub use path::{DB_FILE, default_path};
pub use pool::ReadPool;
pub use reader::Reader;
pub use schema::SCHEMA_VERSION;
pub use shape::{
    Block, BlockKind, Landed, NewBlock, Ref, RequestMeta, Row, Structure, Submit, Table,
};
pub use tree::{TurnUsage, UsageStamp, contains_range_id, merge_ranges};
pub use writer::Writer;
