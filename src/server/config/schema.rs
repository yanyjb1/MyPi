// The whole schema: one declaration per key, expanded into the table and the typed constants.

use super::registry::{BoolOrInt, DefaultValue, Key, Kind, TypedKey, keys};

const NO_ARGS: &[&str] = &[];

pub(crate) const STREAMING: &[&str] = &["immediate", "buffered"];

keys! {
    KEY_CONFIG_SERVER_API_DEFAULT_MODEL: Option<String> = "config", "server.api", "defaultModel", Text, DefaultValue::Null, "Model requests use unless the session says otherwise.";
    KEY_CONFIG_SERVER_REQUEST_STREAMING: String = "config", "server.request", "streaming", Text, DefaultValue::Text("immediate"), "immediate = every chunk; buffered = one piece per block.";
    KEY_CONFIG_SERVER_REQUEST_MAX_RETRIES: i64 = "config", "server.request", "maxRetries", Int, DefaultValue::Int(10), "Attempts after the first before a request fails.";
    KEY_CONFIG_SERVER_REQUEST_RETRY_INTERVAL: i64 = "config", "server.request", "retryInterval", Int, DefaultValue::Int(30), "Seconds between retry attempts.";
    KEY_CONFIG_SERVER_REQUEST_RETRY_TIMEOUT: i64 = "config", "server.request", "retryTimeout", Int, DefaultValue::Int(120), "Seconds one attempt waits for the response head.";
    KEY_CONFIG_SERVER_REQUEST_COMPACT_RETAIN_TAIL: i64 = "config", "server.request.compact", "retainTail", Int, DefaultValue::Int(0), "Characters of the tail a compaction keeps verbatim; 0 summarizes the whole history.";
    KEY_CONFIG_SERVER_REQUEST_COMPACT_INSTRUCTION_FILE: Option<String> = "config", "server.request.compact", "instructionFile", Text, DefaultValue::Null, "Compaction instruction file; a profile's compact.md wins.";
    KEY_CONFIG_SERVER_AGENT_LOOP_MAX_TOOL_CALLS: BoolOrInt = "config", "server.agent.loop", "maxToolCalls", BoolOrInt, DefaultValue::Int(20000), "Fence on tool-call rounds; false turns it off.";
    KEY_CONFIG_SERVER_AGENT_LOOP_SCROOGE: bool = "config", "server.agent.loop", "scrooge", Bool, DefaultValue::Bool(false), "Forbid a model change in-session.";
    KEY_CONFIG_SERVER_AGENT_LOOP_AUTO_PREPARE: bool = "config", "server.agent.loop", "autoPrepare", Bool, DefaultValue::Bool(false), "Prepend the workspace preparation to a session's first message and to the first message after a compaction.";
    KEY_CONFIG_SERVER_AGENT_SKILL_AUTO_INJECTION: bool = "config", "server.agent", "skillAutoInjection", Bool, DefaultValue::Bool(true), "Inject available skill names and descriptions into a new session's first message.";
    KEY_CONFIG_SERVER_AGENT_SUBAGENT_MAX_TOOL_CALLS: i64 = "config", "server.agent.subagent", "maxToolCalls", Int, DefaultValue::Int(1000), "Non-final tool calls one child may make.";
    KEY_CONFIG_SERVER_AGENT_SUBAGENT_TIMEOUT_SECS: i64 = "config", "server.agent.subagent", "timeoutSecs", Int, DefaultValue::Int(3600), "How long one sub-session may run before it is stopped.";
    KEY_CONFIG_SERVER_AGENT_SUBAGENT_TEMPLATE_AUTO_INJECTION: bool = "config", "server.agent.subagent", "templateAutoInjection", Bool, DefaultValue::Bool(true), "Inject available global task template names into a new session's system prompt.";
    KEY_CONFIG_SERVER_AGENT_TOOLS_SHELL: Option<String> = "config", "server.agent.tools", "shell", Text, DefaultValue::Null, "Shell that runs one command line: bash, zsh, pwsh or niu; detected once at first start and written here.";
    KEY_CONFIG_SERVER_AGENT_TOOLS_SHELL_TIMEOUT: i64 = "config", "server.agent.tools", "shellTimeout", Int, DefaultValue::Int(600), "Cap on one shell command, in seconds.";
    KEY_CONFIG_SERVER_AGENT_TOOLS_AUDIT_YOURSELF: bool = "config", "server.agent.tools", "auditYourself", Bool, DefaultValue::Bool(false), "Ask the user to approve warn-tier tool actions once instead of running them with a warning.";
    KEY_CONFIG_SERVER_AGENT_TOOLS_OUTPUT_MAX_LINES: i64 = "config", "server.agent.tools", "outputMaxLines", Int, DefaultValue::Int(120), "Lines of one tool result kept inline.";
    KEY_CONFIG_SERVER_AGENT_TOOLS_OUTPUT_MAX_BYTES: i64 = "config", "server.agent.tools", "outputMaxBytes", Int, DefaultValue::Int(32768), "Bytes of one tool result kept inline.";
    KEY_CONFIG_SERVER_AGENT_TOOLS_ALIASES: Vec<String> = "config", "server.agent.tools", "aliases", List, DefaultValue::List(NO_ARGS), "User aliases as `name=command`; fixed for every session.";
    KEY_CONFIG_SERVER_AGENT_TOOLS_MEMO_FOLDER: String = "config", "server.agent.tools", "memoFolder", Text, DefaultValue::Text(""), "Where memo exports land; empty = the platform's download folder.";
    KEY_CONFIG_SERVER_AGENT_TOOLS_READ_PERSISTENT_DOCS: Vec<String> = "config", "server.agent.tools.read", "persistentDocs", List, DefaultValue::List(&["DESIGN"]), "Documents the user keeps current: `.md` stems, upper-cased; no listing dates them.";
    KEY_CONFIG_SERVER_AGENT_TOOLS_GREP_DEEP_MAX: i64 = "config", "server.agent.tools.grep", "deepMax", Int, DefaultValue::Int(6), "Items a grep answer expands whole, every line of them.";
    KEY_CONFIG_SERVER_AGENT_TOOLS_GREP_FOLD_MAX: i64 = "config", "server.agent.tools.grep", "foldMax", Int, DefaultValue::Int(25), "Items grep sketches; more than this folds to per-file counts.";
    KEY_CONFIG_SERVER_AGENT_TOOLS_FS_LANG_SUPPORT: bool = "config", "server.agent.tools.fs", "langSupport", Bool, DefaultValue::Bool(true), "Run external language tools (syntax parse gates, static checks, targeted tests, and commit-time formatting) on FS writes; false skips them.";
    KEY_CONFIG_SERVER_AGENT_TOOLS_BROWSER_BIN: Option<String> = "config", "server.agent.tools.browser", "bin", Text, DefaultValue::Null, "The browser executable; required before the browser tool can launch one.";
    KEY_CONFIG_SERVER_AGENT_TOOLS_BROWSER_PROFILE_DIR: Option<String> = "config", "server.agent.tools.browser", "profileDir", Text, DefaultValue::Null, "Persistent browser profile directory; empty = a directory under the data dir.";
    KEY_CONFIG_SERVER_AGENT_TOOLS_BROWSER_IDLE_SECS: i64 = "config", "server.agent.tools.browser", "idleSecs", Int, DefaultValue::Int(600), "Seconds without web activity before the browser process is closed.";
    KEY_CONFIG_SERVER_AGENT_TOOLS_BROWSER_EXTRA_ARGS: Vec<String> = "config", "server.agent.tools.browser", "extraArgs", List, DefaultValue::List(NO_ARGS), "Extra argv appended to the browser launch.";
    KEY_CONFIG_SERVER_AGENT_TOOLS_KAIROS_MAX_CONCURRENT: i64 = "config", "server.agent.tools.kairos", "maxConcurrent", Int, DefaultValue::Int(4), "Background jobs allowed at once in one session.";
    KEY_CONFIG_SERVER_AGENT_TOOLS_KAIROS_TIMEOUT_SECS: i64 = "config", "server.agent.tools.kairos", "timeoutSecs", Int, DefaultValue::Int(3600), "Default background-job timeout.";
    KEY_CONFIG_SERVER_AGENT_TOOLS_KAIROS_MAX_OUTPUT_BYTES: i64 = "config", "server.agent.tools.kairos", "maxOutputBytes", Int, DefaultValue::Int(8388608), "Bytes captured per background job.";
    KEY_CONFIG_SERVER_AGENT_TOOLS_KAIROS_MAX_RETAINED: i64 = "config", "server.agent.tools.kairos", "maxRetained", Int, DefaultValue::Int(8), "Completed unread results kept per session.";
    KEY_CONFIG_SERVER_PLATFORM_TIMEZONE: Option<String> = "config", "server.platform", "timezone", Text, DefaultValue::Null, "Fixed UTC offset, e.g. UTC+8; empty or a name = the machine's offset.";
    KEY_CONFIG_SERVER_PLATFORM_HOME: Option<String> = "config", "server.platform", "home", Text, DefaultValue::Null, "What `~` stands for everywhere; empty = this platform's own home directory.";
    KEY_CONFIG_SERVER_PLATFORM_IPC: String = "config", "server.platform", "ipc", Text, DefaultValue::Text("os"), "Cross-process endpoint: os, or unix/pipe on the matching platform.";
    KEY_CONFIG_SERVER_PRUNE_ON_REWIND: bool = "config", "server", "pruneOnRewind", Bool, DefaultValue::Bool(false), "On a rewind, true prunes in place and false forks a new branch.";
    KEY_CONFIG_UI_LANG: String = "config", "ui", "lang", Text, DefaultValue::Text("en"), "The terminal front end's display language: en or zh; anything else keeps en.";
    KEY_CONFIG_UI_TUI_HISTORY_CACHE_MARGIN: i64 = "config", "ui.tui.zone.main.history", "cacheMargin", Int, DefaultValue::Int(64), "Blocks kept in the history zone's product layer.";
    KEY_CONFIG_UI_TUI_HISTORY_FOCUS_LINE: i64 = "config", "ui.tui.zone.main.history", "focusLine", Int, DefaultValue::Int(3), "Screen row the sight line sits on, counted from the top of the history zone.";
    KEY_CONFIG_UI_TUI_HISTORY_CARD_FOLD_BUDGET: i64 = "config", "ui.tui.zone.main.history", "cardFoldBudget", Int, DefaultValue::Int(10), "Rows a card head or its tail may take before it folds; the fold keeps row one, the placeholder and the last eight.";
    KEY_CONFIG_UI_TUI_HISTORY_SCROLL_HEIGHT: i64 = "config", "ui.tui.zone.main.history", "scrollHeight", Int, DefaultValue::Int(5), "Screen rows one wheel notch walks.";
    KEY_CONFIG_UI_TUI_HISTORY_OVERSCAN: i64 = "config", "ui.tui.zone.main.history", "overscan", Int, DefaultValue::Int(12), "Blocks kept in hand past the screen's edge in the direction the reader moves.";
    KEY_CONFIG_UI_TUI_HISTORY_TODO_FOLD: BoolOrInt = "config", "ui.tui.zone.main.history", "todoFold", BoolOrInt, DefaultValue::Bool(false), "Fold the task list; true = 8 rows, N = N rows.";
    KEY_CONFIG_UI_TUI_FX_USD_CNY: f64 = "config", "ui.tui.fx", "usdCny", Float, DefaultValue::Float(6.0), "1 USD in CNY, for display only.";
    KEY_CONFIG_UI_TUI_FX_CURRENCY: String = "config", "ui.tui.fx", "currency", Text, DefaultValue::Text("CNY"), "The currency the cost pill counts in: CNY or USD.";
    KEY_CONFIG_UI_TUI_DECO_GIT_SCAN: i64 = "config", "ui.tui.zone.main.input.deco", "gitScanInterval", Int, DefaultValue::Int(3), "Seconds between git scans of the workspace.";
    KEY_CONFIG_UI_TUI_RESERVED_USAGE_ALIGN: String = "config", "ui.tui.zone.main.reserved", "usageAlign", Text, DefaultValue::Text("center"), "Horizontal placement of the usage panel's block: left, center or right.";
    KEY_CONFIG_UI_TUI_TREE_CHERISH: bool = "config", "ui.tui.zone.tree", "cherishYourWords", Bool, DefaultValue::Bool(false), "Keep Enter away from rewind: the tree's Enter and Shift+Enter swap when true.";
    KEY_CONFIG_UI_TUI_THEME_SYNTAX: String = "config", "ui.tui.theme", "syntax", Text, DefaultValue::Text("titanium"), "Syntax palette: a name under the themes folder, or a path to a palette file.";
}
