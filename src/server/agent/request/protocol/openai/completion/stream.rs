// Chat Completions: SSE deltas in, pieces and blocks out.

use crate::platform::stop::Stop;
use std::borrow::Cow;
use std::io::BufRead;

use anyhow::Context as _;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::server::agent::request::contract::Kind;
use crate::server::agent::request::live::Stream;
use crate::server::agent::request::message::{AssistantMessage, Usage};
use crate::server::agent::request::protocol::blocks;
use crate::server::agent::request::protocol::stitch::Calls;
use crate::server::agent::request::protocol::stream;
use crate::server::agent::request::protocol::{Output, silence};

#[derive(Debug, Deserialize)]
pub(crate) struct ApiUsage {
    #[serde(default)]
    pub(crate) prompt_tokens: u64,
    #[serde(default)]
    pub(crate) completion_tokens: u64,
    #[serde(default)]
    pub(crate) completion_tokens_details: Option<CompletionDetails>,
    #[serde(default)]
    pub(crate) prompt_tokens_details: Option<PromptDetails>,
    #[serde(default)]
    pub(crate) cached_tokens: Option<u64>,
    #[serde(default)]
    pub(crate) prompt_cache_hit_tokens: Option<u64>,
    #[serde(default)]
    pub(crate) cache_read_input_tokens: Option<u64>,
    #[serde(default)]
    pub(crate) cache_creation_input_tokens: Option<u64>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct CompletionDetails {
    #[serde(default)]
    pub(crate) reasoning_tokens: Option<u64>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct PromptDetails {
    #[serde(default)]
    pub(crate) cached_tokens: Option<u64>,
    #[serde(default)]
    pub(crate) cache_write_tokens: Option<u64>,
    #[serde(default)]
    pub(crate) cache_creation_input_tokens: Option<u64>,
}

impl From<ApiUsage> for Usage {
    fn from(u: ApiUsage) -> Self {
        let cached = [
            u.cached_tokens,
            u.prompt_tokens_details
                .as_ref()
                .and_then(|d| d.cached_tokens),
            u.prompt_cache_hit_tokens,
            u.cache_read_input_tokens,
        ]
        .into_iter()
        .flatten()
        .find(|n| *n > 0)
        .unwrap_or(0);
        let written = [
            u.prompt_tokens_details
                .as_ref()
                .and_then(|d| d.cache_write_tokens),
            u.prompt_tokens_details
                .as_ref()
                .and_then(|d| d.cache_creation_input_tokens),
            u.cache_creation_input_tokens,
        ]
        .into_iter()
        .flatten()
        .find(|n| *n > 0)
        .unwrap_or(0);
        Usage {
            prompt: u.prompt_tokens,
            completion: u.completion_tokens,
            cached,
            cache_write: written,
            reasoning: u
                .completion_tokens_details
                .and_then(|d| d.reasoning_tokens)
                .unwrap_or(0),
        }
    }
}

#[derive(Deserialize)]
struct Chunk<'a> {
    #[serde(default)]
    usage: Option<ApiUsage>,
    #[serde(default, borrow)]
    choices: Vec<Choice<'a>>,
}

#[derive(Deserialize)]
struct Choice<'a> {
    #[serde(default, borrow)]
    delta: Delta<'a>,
    #[serde(default, borrow)]
    finish_reason: Option<Cow<'a, str>>,
}

#[derive(Default, Deserialize)]
struct Delta<'a> {
    #[serde(default, borrow)]
    reasoning_content: Option<Cow<'a, str>>,
    #[serde(default, borrow)]
    reasoning: Option<Cow<'a, str>>,
    #[serde(default, borrow)]
    reasoning_text: Option<Cow<'a, str>>,
    #[serde(default, borrow)]
    content: Option<Cow<'a, str>>,
    #[serde(default)]
    tool_calls: Option<Vec<Value>>,
}

pub(crate) fn decode(
    mut reader: Box<dyn BufRead>,
    out: &mut dyn Output,
    cancel: &Stop,
) -> anyhow::Result<AssistantMessage> {
    let mut content = String::new();
    let mut reasoning = String::new();
    let mut finish: Option<String> = None;
    let mut usage = Usage::default();
    let mut calls = Calls::default();

    let interrupted = stream::data(reader.as_mut(), cancel, |payload| {
        let chunk: Chunk<'_> = serde_json::from_str(payload)
            .with_context(|| format!("malformed stream chunk: {payload}"))?;

        if let Some(parsed) = chunk.usage {
            usage = Usage::from(parsed);
        }

        let Some(choice) = chunk.choices.into_iter().next() else {
            return Ok(true);
        };
        let delta = choice.delta;

        for piece in [
            delta.reasoning_content,
            delta.reasoning,
            delta.reasoning_text,
        ] {
            let Some(piece) = piece else {
                continue;
            };
            if !piece.is_empty() {
                reasoning.push_str(&piece);
                out.stream(Stream::thinking(piece.into_owned()));
            }
            break;
        }

        if let Some(text) = delta.content
            && !text.is_empty()
        {
            content.push_str(&text);
            out.stream(Stream::text(text.into_owned()));
        }

        if let Some(tool_calls) = delta.tool_calls {
            let delta_val = json!({ "tool_calls": tool_calls });
            calls.feed(&delta_val, &mut |call_id, name, text| {
                out.stream(Stream::arguments(
                    call_id.to_string(),
                    name.to_string(),
                    text.to_string(),
                ));
            })?;
        }
        if let Some(reason) = choice.finish_reason {
            finish = Some(reason.into_owned());
        }
        Ok(true)
    })?;

    let placed = calls.finish(interrupted, finish.as_deref())?;
    if !reasoning.is_empty() {
        out.block(blocks::text(Kind::Reasoning, &reasoning));
    }

    if placed.is_empty() {
        if !content.is_empty() {
            out.block(blocks::assistant(&content));
        } else if !interrupted {
            return Err(silence(finish.as_deref()));
        }
    } else {
        if !content.is_empty() {
            out.block(blocks::assistant(&content));
        }
        for (i, call) in placed.iter().enumerate() {
            out.block(blocks::call(call, i == 0));
        }
    }

    Ok(AssistantMessage {
        content,
        calls: placed,
        usage,
        reasoning: (!reasoning.is_empty()).then_some(reasoning),
        interrupted,
    })
}
