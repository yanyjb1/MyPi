// One provider connection: its protocol, its model, and its retry policy.

use crate::platform::stop::Stop;
use std::time::Duration;

use anyhow::Result;

use crate::server::agent::contract::live::Line;
use crate::server::agent::contract::message::AssistantMessage;
use crate::server::agent::request::protocol::{Endpoint, Output, Protocol, ProtocolRequest};
use crate::server::agent::request::retry::{self, Class, Failure, RetryPolicy};
use crate::server::agent::request::transport::link::Link;
use crate::server::config::{Header, Provider};

// One provider, one model, one protocol instance.
pub struct Client {
    endpoint: Endpoint,
    protocol: Box<dyn Protocol>,
    model: String,
    pub(crate) retry: RetryPolicy,
    // The provider's own lines, in the order `models.yml` wrote them.
    custom: Vec<Header>,
    // Statuses that retry on top of the built-in `429`.
    retry_statuses: Vec<u16>,
}

impl Client {
    pub fn new(provider: &Provider, model: &str, retry: RetryPolicy) -> Self {
        let base_url = provider.base_url.trim_end_matches('/').to_string();
        Self {
            endpoint: Endpoint {
                base_url: base_url.clone(),
                api_key: provider.api_key.clone(),
                auth_header: provider.auth_header,
            },
            protocol: super::super::protocol::build(provider.protocol),
            model: model.to_string(),
            retry,
            custom: provider.custom_headers.clone(),
            retry_statuses: provider.retry_statuses.clone(),
        }
    }

    pub fn model(&self) -> &str {
        &self.model
    }

    // The provider's own lines, in the order its entry wrote them.
    pub(crate) fn custom(&self) -> &[Header] {
        &self.custom
    }

    // One call, retried per policy. A transport failure announces itself once; a torn tool call is resent silently before it settles.
    pub fn complete(
        &self,
        req: ProtocolRequest<'_>,
        out: &mut dyn Output,
        line: &Line,
        cancel: &Stop,
        link: &std::sync::Arc<Link>,
        round: &mut super::headers::Round<'_>,
    ) -> Result<AssistantMessage> {
        let mut emitted = false;
        let mut attempt = 0u32;
        let mut broken = 0u32;

        let wire = self.protocol.request(&self.endpoint, &req)?;
        // Drop the borrowed message list before waiting on the network stream.
        drop(req);
        loop {
            if cancel.is_stopped() {
                break Err(anyhow::Error::new(Failure::Cancelled));
            }
            let attempt_result = super::send(self, link, &wire, round).and_then(|reader| {
                let mut tracked = Tracked {
                    inner: out,
                    emitted: &mut emitted,
                };
                self.protocol.decode(reader, &mut tracked, cancel)
            });
            match attempt_result {
                Ok(message) => break Ok(message),
                Err(e) => {
                    let Some(failure) = e.downcast_ref::<Failure>() else {
                        break Err(e);
                    };
                    let cancelled = cancel.is_stopped();
                    let class = retry::classify(failure, emitted, cancelled, &self.retry_statuses);
                    if class == Class::Fatal {
                        if !cancelled {
                            line.send(crate::server::agent::contract::live::Element::Notice(
                                retry::notice(failure, self.retry.timeout),
                            ));
                        }
                        crate::platform::log::error(&self.model, format!("{e:#}"));
                        break Err(e);
                    }
                    if matches!(failure, Failure::BrokenCall { .. }) {
                        if broken >= 3 {
                            break Err(e);
                        }
                        broken += 1;
                        out.reset();
                        emitted = false;
                        link.reset();
                        continue;
                    }
                    if cancel.is_stopped() {
                        break Err(anyhow::Error::new(Failure::Cancelled));
                    }
                    line.send(crate::server::agent::contract::live::Element::Notice(
                        retry::notice(failure, self.retry.timeout),
                    ));
                    attempt += 1;
                    crate::platform::log::warn(
                        &self.model,
                        format!(
                            "request failed: {e:#}; retrying {attempt}/{}",
                            self.retry.max_retries
                        ),
                    );
                    if attempt > self.retry.max_retries {
                        break Err(e);
                    }
                    link.reset();
                    if !wait(cancel, self.retry.interval) {
                        break Err(anyhow::Error::new(Failure::Cancelled));
                    }
                }
            }
        }
    }
}

// Sleep in slices so an interrupt is heard before the interval ends.
fn wait(cancel: &Stop, total: Duration) -> bool {
    const STEP: Duration = Duration::from_millis(50);
    let mut left = total;
    while !left.is_zero() {
        if cancel.is_stopped() {
            return false;
        }
        let slice = left.min(STEP);
        std::thread::sleep(slice);
        left = left.saturating_sub(slice);
    }
    !cancel.is_stopped()
}

// Counts whether anything reached the front end: a plain retry would duplicate it, so only a torn call clears and resends.
struct Tracked<'a> {
    inner: &'a mut dyn Output,
    emitted: &'a mut bool,
}

impl Output for Tracked<'_> {
    fn stream(&mut self, piece: crate::server::agent::contract::live::Stream) {
        *self.emitted = true;
        self.inner.stream(piece);
    }

    fn block(&mut self, block: crate::server::agent::contract::types::Block) {
        *self.emitted = true;
        self.inner.block(block);
    }
}
