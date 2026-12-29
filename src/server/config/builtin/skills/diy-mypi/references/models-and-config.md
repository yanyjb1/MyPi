# Models and Configuration Reference

## 1. Three-Layer Precedence for `config.yaml`

Resolved highest to lowest per key (an invalid key warns and falls back rather than failing startup):

1. Project local: `<cwd>/.mypi/config.yaml` (startup directory only; never walks parent directories)
2. Global config dir: `~/.config/mypi/config.yaml` (Windows: `%APPDATA%\mypi\config.yaml`)
3. Built-in defaults (`src/server/config/schema.rs`)

Full sandbox isolation for experiments:

```bash
MYPI_CONFIG_DIR=/tmp/mypi-exp XDG_DATA_HOME=/tmp/mypi-exp-data mypi
```

## 2. `models.yml` Schema and Extensions

Required per model: `id`, `contextWindow`, `maxOutputTokens`.

```yaml
providers:
  custom:
    baseUrl: https://your-gateway.example/v1
    protocol: openai-completion
    apiKey: ${MY_GATEWAY_KEY}
    authHeader: true
    retry_statuses: [400, 403, 502, 503]
    custom_headers:
      - X-Session-Id: "{{uuid_session}}"
      - X-Compact-Epoch: "{{uuid_compact}}"
      - X-Req-Trace: "mypi-{{random8_request}}"
      - User-Agent: ""
    models:
      - id: my-reasoner
        name: My Reasoner
        contextWindow: 200000
        maxOutputTokens: 16384
        vision: true
        subagent: true
        reasoningEfforts: [low, medium, high]
        currency: USD
        cost:
          input: 3.0
          output: 15.0
          cacheRead: 0.3
          cacheWrite: 3.75
```

Key notes:

- `protocol`: `openai-completion` (sends `max_completion_tokens`) or `openai-deepseek` (sends `max_tokens`).
- `apiKey`: plain text or `${ENV_VAR}` expansion; set `authHeader: false` when a local gateway needs no auth header.
- `custom_headers`: applied in order; empty string `""` removes a built-in header (`User-Agent`, `Accept`, etc.); placeholders `{{uuid_<scale>}}`, `{{uuid4_<scale>}}`, `{{random<N>_<scale>}}`, `{{hex<N>_<scale>}}`, `{{timestamp_<scale>}}`, and `{{timestamp_ms_<scale>}}` support `session`, `compact`, `request`, `onetime`.
- `subagent: true`: allows `task` tool to dispatch this model to subagents.
- `reasoningEfforts`: enables `/effort <rung>` in TUI and effort pills in WebUI.

## 3. Common `config.yaml` Keys

```yaml
config:
  server:
    pruneOnRewind: false
    api:
      defaultModel: "deepseek:deepseek-chat"
    agent:
      skillAutoInjection: true
      loop:
        autoPrepare: true
    platform:
      timezone: UTC+8
      stamp:
        enabled: true
        prefix: "Last Time You Replied: {last}\n"
        suffix: "\nSent From {now}"
  ui:
    lang: zh
    tui:
      theme:
        syntax: tokyo-night
      fx:
        currency: CNY
        usdCny: 7.2
      zone:
        tree:
          cherishYourWords: true
        main:
          history:
            focusLine: 3
            scrollHeight: 5
            cardFoldBudget: 10
            todoFold: 8
```

- `pruneOnRewind: false`: keeps conversation branches on rewind instead of pruning in place.
- `cherishYourWords: true`: swaps `Enter` and `Shift+Enter` in the history tree to prevent accidental rewinds.
