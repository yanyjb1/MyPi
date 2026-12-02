// Which protocol a browser answers, and how its tabs are added, listed and dropped.

use std::sync::Arc;

use super::view::{Tab, View};
use super::wire::Knocker;
use super::{bidi, cdp, probe};

// The kernel a browser answered on, found by asking rather than by naming an executable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kernel {
    Cdp,
    Bidi,
}

// A browser on a port: which protocol it speaks, and how to add, list and drop its tabs.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Seat {
    kernel: Kernel,
    pub(crate) port: u16,
}

impl Seat {
    // A seat whose kernel and port a probe already answered.
    pub(crate) fn new(kernel: Kernel, port: u16) -> Seat {
        Seat { kernel, port }
    }

    pub(crate) fn probe(port: u16) -> anyhow::Result<Seat> {
        probe::seat(port)
    }

    pub(crate) fn tabs(&self) -> anyhow::Result<Vec<Tab>> {
        match self.kernel {
            Kernel::Cdp => cdp::tabs(self.port),
            Kernel::Bidi => bidi::tabs(self.port),
        }
    }

    pub(crate) fn open(&self, url: &str) -> anyhow::Result<Tab> {
        match self.kernel {
            Kernel::Cdp => cdp::open(self.port, url),
            Kernel::Bidi => bidi::open_tab(self.port, url),
        }
    }

    pub(crate) fn shut(&self, id: &str) {
        match self.kernel {
            Kernel::Cdp => cdp::shut(self.port, id),
            Kernel::Bidi => bidi::shut(self.port, id),
        }
    }

    pub(crate) fn view(&self, tab: &Tab, knocker: Arc<Knocker>) -> anyhow::Result<Box<dyn View>> {
        match self.kernel {
            Kernel::Cdp => Ok(Box::new(cdp::Cdp::connect(tab, knocker)?)),
            Kernel::Bidi => Ok(Box::new(bidi::Bidi::connect(self.port, tab, knocker)?)),
        }
    }
}
