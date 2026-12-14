// The prefetch layer: the laid segments around the screen, whole segments in and out.

pub(crate) mod color;
mod draw;
mod run;

pub(crate) use draw::{Draw, Probe, Start};
pub(crate) use run::Run;
