// The product layer: a block in, segments or rows out, kept by block.

pub(crate) mod card;
pub(crate) mod compact;
pub(crate) mod fold;
mod notice;
mod opts;
pub(crate) mod pin;
mod products;
pub(crate) mod segment;
pub(crate) mod table;
mod text;
mod todo;
mod user;
mod wake;

pub(crate) use opts::Opts;
pub(crate) use pin::esc_row;
pub(crate) use products::{Phase, Product, Shape, grow, of, paint_spans, shape_of};
pub(crate) use todo::{Task, TodoPanel};
