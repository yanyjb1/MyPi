// One browser handle: the process it owns, and how it is closed.

use super::port::port_alive;
use crate::browser::driver::Seat;
use crate::platform::proc::Process;

// A browser: one this process launched, which it also closes.
pub(crate) struct Browser {
    process: Option<Process>,
    seat: Seat,
}

impl Browser {
    // A browser whose port and protocol a launch already answered.
    pub(crate) fn new(process: Process, seat: Seat) -> Browser {
        Browser {
            process: Some(process),
            seat,
        }
    }

    pub(crate) fn seat(&self) -> Seat {
        self.seat
    }

    // True while the port still answers and the process has not exited.
    pub(crate) fn alive(&mut self) -> bool {
        match self.process.as_ref().map(Process::try_wait) {
            Some(Ok(None)) => port_alive(self.seat.port),
            _ => false,
        }
    }

    pub(crate) fn stop(&mut self) {
        if let Some(process) = self.process.as_ref() {
            process.stop();
            let _ = process.wait_timeout(std::time::Duration::from_millis(50));
        }
        self.process = None;
    }
}

impl Drop for Browser {
    fn drop(&mut self) {
        self.stop();
    }
}
