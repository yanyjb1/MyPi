CREATE TABLE IF NOT EXISTS sessions (
    id             INTEGER PRIMARY KEY AUTOINCREMENT,
    name           TEXT,
    started_at     TEXT NOT NULL,
    cwd            TEXT,
    provider       TEXT,
    model          TEXT,
    anchor         INTEGER,
    meta           INTEGER,
    parent         INTEGER,
    sampling       TEXT
);
CREATE TABLE IF NOT EXISTS session_stats (
    session_id INTEGER PRIMARY KEY,
    first_user TEXT,
    bytes      INTEGER NOT NULL DEFAULT 0,
    last_ts    TEXT,
    rounds     INTEGER NOT NULL DEFAULT 0,
    memos      INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS session_turns (
    session_id    INTEGER NOT NULL REFERENCES sessions(id),
    idx           INTEGER NOT NULL,
    turn_id       INTEGER NOT NULL,
    is_compaction INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (session_id, idx)
);
CREATE INDEX IF NOT EXISTS session_turns_by_turn ON session_turns(turn_id);
CREATE TABLE IF NOT EXISTS turns (
    turn_id            INTEGER PRIMARY KEY AUTOINCREMENT,
    blocks             TEXT NOT NULL DEFAULT '[]',
    stop_reason        TEXT,
    provider           TEXT,
    model              TEXT
);
CREATE TABLE IF NOT EXISTS request_meta (
    request_id  INTEGER PRIMARY KEY AUTOINCREMENT,
    hash        TEXT NOT NULL UNIQUE,
    model           TEXT NOT NULL,
    provider        TEXT NOT NULL,
    system          TEXT NOT NULL,
    tools_json      TEXT NOT NULL,
    baseline_prompt INTEGER
);
CREATE TABLE IF NOT EXISTS blocks (
    block_id           INTEGER PRIMARY KEY AUTOINCREMENT,
    type               TEXT NOT NULL,
    content            TEXT,
    prefix             TEXT,
    suffix             TEXT,
    usage_total        INTEGER,
    usage_prompt       INTEGER,
    usage_completion   INTEGER,
    usage_cached       INTEGER,
    usage_cache_write  INTEGER,
    usage_reasoning    INTEGER,
    call_id            TEXT,
    name               TEXT,
    args               TEXT,
    intent             TEXT,
    text               TEXT,
    first              INTEGER,
    ok                 TEXT,
    result             TEXT,
    memo               TEXT,
    duration_ms        INTEGER,
    ts                 TEXT,
    images             TEXT
);
CREATE TABLE IF NOT EXISTS cwd_history (
    session_id INTEGER NOT NULL REFERENCES sessions(id),
    turn_id    INTEGER NOT NULL,
    cwd        TEXT NOT NULL,
    PRIMARY KEY (session_id, turn_id)
);
CREATE TABLE IF NOT EXISTS artifacts (
    block_id    INTEGER PRIMARY KEY,
    name        TEXT NOT NULL,
    total_lines INTEGER NOT NULL,
    content     TEXT NOT NULL,
    hash        TEXT NOT NULL,
    reference   TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS artifacts_by_reference ON artifacts(reference);
CREATE TABLE IF NOT EXISTS memos (
    id      INTEGER PRIMARY KEY AUTOINCREMENT,
    anchor  INTEGER,
    name    TEXT NOT NULL,
    content TEXT NOT NULL,
    ts      TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS memos_by_anchor ON memos(anchor, name, id);
CREATE INDEX IF NOT EXISTS memos_global ON memos(name, id) WHERE anchor IS NULL;
CREATE TABLE IF NOT EXISTS aliases (
    id      INTEGER PRIMARY KEY AUTOINCREMENT,
    anchor  INTEGER NOT NULL,
    name    TEXT NOT NULL,
    command TEXT NOT NULL,
    ts      TEXT NOT NULL
);
CREATE UNIQUE INDEX IF NOT EXISTS aliases_by_anchor ON aliases(anchor, name);
CREATE INDEX IF NOT EXISTS blocks_by_call ON blocks(call_id);
CREATE INDEX IF NOT EXISTS blocks_by_kind ON blocks(type, name, block_id);
CREATE INDEX IF NOT EXISTS sessions_by_parent ON sessions(parent);
CREATE INDEX IF NOT EXISTS sessions_by_anchor ON sessions(anchor);
