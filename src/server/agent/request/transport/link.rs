// One session's connection to its model host: kept across laps, dropped on interrupt, dialled fresh when stale.

use std::sync::{Arc, Mutex};

use anyhow::{Result, anyhow};

use crate::platform::http::{Connector, Request, Response};
use crate::platform::stop::Stop;

pub struct Link {
    // The one reusable connection; a request holds the lock only while it writes its head and reads the reply's head.
    connector: Mutex<Connector>,
    // The session's stop: the very one an interrupt raises, so a blocked read is cut on that same signal.
    stop: Arc<Stop>,
}

impl Link {
    pub fn new(stop: Arc<Stop>) -> Arc<Self> {
        Arc::new(Self {
            connector: Mutex::new(Connector::new()),
            stop,
        })
    }

    // Send one request on the session's connection and hand back the head; the body streams until read or dropped.
    pub fn exchange(
        &self,
        req: &Request,
        head: std::time::Duration,
        idle: std::time::Duration,
    ) -> Result<Response> {
        let mut connector = self
            .connector
            .lock()
            .map_err(|_| anyhow!("connection lock poisoned"))?;
        let response = connector.exchange(req, Some(&self.stop), true, Some(head))?;
        response.body.set_read_timeout(idle);
        Ok(response)
    }

    // Drop the connection; the next request dials anew. Called after a broken or interrupted exchange.
    pub fn reset(&self) {
        if let Ok(mut connector) = self.connector.lock() {
            connector.reset();
        }
    }
}
