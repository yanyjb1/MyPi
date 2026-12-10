// Every major zone, in `ZoneId` order.

#[cfg(feature = "figures_in_tui")]
use super::FiguresZone;
use super::contract::Zone;
use super::{HubZone, MainZone, ResumeZone, TreeZone};

pub fn zones() -> Vec<Box<dyn Zone>> {
    vec![
        Box::new(MainZone::default()),
        Box::new(ResumeZone::default()),
        Box::new(TreeZone::default()),
        Box::new(HubZone::default()),
        #[cfg(feature = "figures_in_tui")]
        Box::new(FiguresZone::default()),
    ]
}
