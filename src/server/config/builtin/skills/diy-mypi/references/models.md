# `models.yml` Reference

`models.yml` is loaded only from the global config directory (never from project `.mypi/`). Missing required fields or malformed YAML causes MyPi to refuse startup.

## Provider Fields (under `providers.<name>`)

Required:
- `baseUrl` (`string`): must start with `http://` or `https://`.
- `protocol` (`string`): `openai-completion`, `openai-deepseek`, `openai-response`, `anthropic-messages`, or `google-gemini`.
- `apiKey` (`string`): plain text or `${ENV_VAR}` expansion; use `""` for unauthenticated local gateways. Env vars referenced via `${ENV_VAR}` are automatically stripped from `shell` and `kairos` subprocesses.
- `models` (`list`): non-empty list of model entries.

Optional:
- `authHeader` (`bool`, default `true`): `false` omits the `Authorization` header completely.
- `retry_statuses` (`list[int]`): extra HTTP status codes to retry in addition to built-in `429` (e.g. `[400, 403, 502, 503]`).
- `custom_headers` (`list[single-pair mapping]`): applied in order; replaces built-in headers (`User-Agent: mypi/<version>`, `Accept: application/json`) or deletes them when value is `""`.

## Model Fields (under `providers.<name>.models[]`)

Required:
- `id` (`string`): wire model ID.
- `contextWindow` (`u64`): context window in tokens.
- `maxOutputTokens` (`u64`): max output tokens per request.

Optional:
- `name` (`string`): display name (defaults to `id`).
- `vision` (`bool`, default `false`): model accepts image inputs.
- `subagent` (`bool`, default `false`): model can be assigned to child sessions via `task`.
- `reasoningEfforts` (`list[string]`): allowed rungs among `none`, `minimal`, `low`, `medium`, `high`, `xhigh`, `max`.
- `currency` (`"CNY" | "USD"`, default `"CNY"`): unit currency for `cost`.
- `cost` (`mapping`): per-1M-token non-negative prices: `input`, `output`, `cacheRead`, `cacheWrite`.
- `multiply` (`list[mapping]`): billing multiplier rules; each rule requires `rate` (positive float) and at least one of `window` (e.g. `"9:00-18:00"`) or `context_above` (token threshold). Highest rate per dimension wins; distinct dimensions multiply.
- `auto_compact` (`u64`): token threshold to trigger automatic compaction.
- `sampling` (`mapping`): optional `temperature` (`float`), `top_p` (`float`), `seed` (`int`).

## Dynamic Placeholders in `custom_headers`

Usable bare or interpolated inside `"prefix-{{...}}"`:
- `uuid_<scale>`: 32 lowercase hex digits
- `uuid4_<scale>`: 36-char hyphenated UUID v4
- `random<N>_<scale>`: `N` decimal digits (`1..=64`)
- `hex<N>_<scale>`: `N` lowercase hex digits (`1..=64`)
- `timestamp_<scale>`: Unix seconds
- `timestamp_ms_<scale>`: Unix milliseconds

Scales:
- `session`: fixed for the session, reset on model switch
- `compact`: fixed per context window, reset after compaction
- `request`: fixed for one turn across retries
- `onetime`: regenerated on every HTTP attempt

## Common Gateway Recipes

OpenRouter:
```yaml
custom_headers:
  - HTTP-Referer: "https://github.com/your-org/your-app"
  - X-Title: "mypi"
```

OpenCode Go / Zen:
```yaml
custom_headers:
  - x-opencode-session: "{{uuid4_session}}"
  - User-Agent: "mypi"
```

Anthropic / Claude Code proxy:
```yaml
custom_headers:
  - X-Claude-Code-Session-Id: "{{uuid4_session}}"
  - x-client-request-id: "{{uuid4_onetime}}"
```

OpenAI / Codex proxy:
```yaml
custom_headers:
  - session-id: "{{uuid4_session}}"
  - x-client-request-id: "{{uuid4_onetime}}"
```

Generic aggregation gateways (Bifrost / LiteLLM / LLMGateway):
```yaml
custom_headers:
  - x-session-id: "{{uuid4_session}}"
  - x-request-id: "{{uuid4_onetime}}"
```

Traceparent + timestamp:
```yaml
custom_headers:
  - traceparent: "00-{{uuid_request}}-{{hex16_onetime}}-01"
  - X-Request-Timestamp: "{{timestamp_ms_onetime}}"
```

Drop default built-in headers:
```yaml
custom_headers:
  - User-Agent: ""
  - Accept: ""
```
