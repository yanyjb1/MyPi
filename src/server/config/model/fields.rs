// The fields `models.yml` accepts, declared here so the model area answers for its own file.

pub(super) const PROVIDER: &[&str] = &[
    "baseUrl",
    "protocol",
    "apiKey",
    "authHeader",
    "models",
    "custom_headers",
    "retry_statuses",
];

pub(super) const MODEL: &[&str] = &[
    "id",
    "name",
    "contextWindow",
    "maxOutputTokens",
    "vision",
    "subagent",
    "reasoningEfforts",
    "currency",
    "cost",
    "multiply",
    "auto_compact",
    "sampling",
];

pub(super) const COST: &[&str] = &["input", "output", "cacheRead", "cacheWrite"];

pub(super) const MULTIPLY: &[&str] = &["rate", "window", "context_above"];

pub(super) const SAMPLING: &[&str] = &["temperature", "top_p", "seed"];

// Every field a keyed read may name, in the spelling the key carries.
pub(super) const SUFFIXES: &[&str] = &[
    "subagent",
    "id",
    "name",
    "currency",
    "contextWindow",
    "maxOutputTokens",
    "vision",
    "reasoningEfforts",
    "cost.input",
    "cost.output",
    "cost.cacheRead",
    "cost.cacheWrite",
    "sampling.temperature",
    "sampling.top_p",
    "sampling.seed",
];
