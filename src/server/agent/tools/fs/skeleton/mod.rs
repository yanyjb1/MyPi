// Unified document view and source projection layer: skeleton extraction, masking, sniffing, and folding.

mod doc;
pub(crate) mod fold;
pub(crate) mod mask;
pub(crate) mod sniff;

pub(crate) use doc::{Doc, numbered, push_line, stains_entry, stains_where, width};
