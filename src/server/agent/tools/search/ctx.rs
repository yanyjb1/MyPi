// The conditions a source runs under: the session's environment, whose stop flag cuts a blocked read.

use std::sync::Arc;

use crate::platform::stop::Stop;
use crate::server::agent::tools::contract::env::Env;

pub(crate) struct Ctx<'a> {
    pub env: &'a Env,
}

impl Ctx<'_> {
    pub(crate) fn stop(&self) -> &Arc<Stop> {
        &self.env.stop
    }
}
