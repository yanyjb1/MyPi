// End-to-end behavioral tests for streaming chat, persistence/resume, tool chains, interrupt, and compaction.

mod common;

use std::time::Duration;

use common::{MockReply, TestEnv};
use mypi::ipc::contract::Frame;
use serde_json::json;

#[test]
fn streaming_chat_persists_and_resumes() {
    let env = TestEnv::start("chat-resume").unwrap();
    env.gateway.push(MockReply::Text {
        thinking: Some("step by step reasoning".to_string()),
        content: "hello from mock assistant".to_string(),
    });

    let mut tui = env.open_tui(None).unwrap();
    tui.run_turn("say hello please", Duration::from_secs(10))
        .unwrap();
    let sid = tui
        .attached
        .expect("session should be created on first turn");
    let screen = tui
        .wait_screen_contains("hello from mock assistant", Duration::from_secs(5))
        .unwrap();
    assert!(screen.contains("say hello please"));
    tui.quit();

    // Reopen a brand new TUI attached to the same session and verify persisted history renders.
    let mut resumed = env.open_tui(Some(sid)).unwrap();
    let resumed_screen = resumed
        .wait_screen_contains("hello from mock assistant", Duration::from_secs(5))
        .unwrap();
    assert!(resumed_screen.contains("say hello please"));
    resumed.quit();
}

#[test]
fn tool_chain_enforces_read_before_splice_and_runs_grep_shell_todo() {
    let env = TestEnv::start("tool-chain").unwrap();
    let target_file = env.work_dir.join("sample.txt");
    std::fs::write(&target_file, "line1 alpha\nline2 beta\nline3 gamma\n").unwrap();

    // 1. Attempt splice BEFORE reading -> must be rejected by the read/write license gate.
    env.gateway.push(MockReply::ToolCall {
        thinking: None,
        call_id: "c_unauth".to_string(),
        name: "splice".to_string(),
        args: json!({
            "path": "sample.txt",
            "edits": [{ "start": "2 line2", "end": "2 line2", "new": "line2 UNAUTHORIZED" }],
            "intent": "try edit without read"
        }),
    });
    // 2. Read the file to acquire write authorization.
    env.gateway.push(MockReply::ToolCall {
        thinking: None,
        call_id: "c_read".to_string(),
        name: "read".to_string(),
        args: json!({
            "files": [{ "path": "sample.txt", "start": "1", "limit": "20" }],
            "intent": "read sample"
        }),
    });
    // 3. Splice line 2 now that the file was read -> must succeed on disk.
    env.gateway.push(MockReply::ToolCall {
        thinking: None,
        call_id: "c_splice".to_string(),
        name: "splice".to_string(),
        args: json!({
            "path": "sample.txt",
            "edits": [{ "start": "2 line2", "end": "2 line2", "new": "line2 UPDATED_BY_SPLICE" }],
            "intent": "update line 2"
        }),
    });
    // 4. Grep for the updated marker.
    env.gateway.push(MockReply::ToolCall {
        thinking: None,
        call_id: "c_grep".to_string(),
        name: "grep".to_string(),
        args: json!({
            "query": "UPDATED_BY_SPLICE",
            "intent": "verify edit"
        }),
    });
    // 5. Run a harmless shell command containing multi-byte UTF-8 text to guard against byte-slicing panics.
    env.gateway.push(MockReply::ToolCall {
        thinking: None,
        call_id: "c_shell".to_string(),
        name: "shell".to_string(),
        args: json!({
            "command": "echo \"SHELL_MARKER_OK\" -m \"- 空列表即零工具\"",
            "intent": "echo marker"
        }),
    });
    // 6. Update todo list.
    env.gateway.push(MockReply::ToolCall {
        thinking: None,
        call_id: "c_todo".to_string(),
        name: "todo".to_string(),
        args: json!({
            "intent": "update checklist",
            "type": "set",
            "items": ["edit sample", "verify result"]
        }),
    });
    // 7. Final assistant summary.
    env.gateway.push(MockReply::Text {
        thinking: None,
        content: "all tools finished".to_string(),
    });

    let rpc = env.rpc().unwrap();
    let init = rpc
        .post("init", json!({ "cwd": env.work_dir.to_string_lossy() }))
        .unwrap();
    let sid = init["session"].as_i64().unwrap();
    rpc.watch(Some(sid)).unwrap();

    let frames = rpc
        .submit_and_wait(sid, "run full tool chain", Duration::from_secs(20))
        .unwrap();

    // Check tool_end outcomes for each call_id.
    let outcome = |cid: &str| -> Option<bool> {
        frames.iter().find_map(|f| {
            if f.kind == "stream"
                && f.payload.get("kind").and_then(|v| v.as_str()) == Some("tool_end")
                && f.payload.get("call_id").and_then(|v| v.as_str()) == Some(cid)
            {
                f.payload
                    .get("ok")
                    .and_then(|v| v.as_array())
                    .and_then(|arr| arr.first())
                    .and_then(|item| item.get("ok"))
                    .and_then(|v| v.as_bool())
            } else {
                None
            }
        })
    };
    assert_eq!(
        outcome("c_unauth"),
        Some(false),
        "splice without read must fail"
    );
    assert_eq!(outcome("c_read"), Some(true), "read must succeed");
    assert_eq!(
        outcome("c_splice"),
        Some(true),
        "splice after read must succeed"
    );
    assert_eq!(outcome("c_grep"), Some(true), "grep must succeed");
    assert_eq!(outcome("c_shell"), Some(true), "shell must succeed");
    assert_eq!(outcome("c_todo"), Some(true), "todo must succeed");

    // Verify the file on disk actually reflects the authorized splice.
    let on_disk = std::fs::read_to_string(&target_file).unwrap();
    assert!(
        on_disk.contains("line2 UPDATED_BY_SPLICE"),
        "disk={on_disk}"
    );
    assert!(!on_disk.contains("UNAUTHORIZED"), "disk={on_disk}");

    // Verify persisted todo state via call/todo.
    let todo = rpc.call("todo", json!({ "session": sid })).unwrap();
    let items = todo["items"]
        .as_array()
        .or_else(|| todo.as_array())
        .expect("todo response should contain items");
    assert_eq!(items.len(), 2);
}

#[test]
fn interrupt_stops_slow_stream_and_allows_next_turn() {
    let env = TestEnv::start("interrupt").unwrap();
    env.gateway.push(MockReply::SlowText {
        chunks: (0..40).map(|i| format!("chunk-{i} ")).collect(),
        delay_ms: 80,
    });
    env.gateway.push(MockReply::Text {
        thinking: None,
        content: "recovered after interrupt".to_string(),
    });

    let rpc = env.rpc().unwrap();
    let init = rpc
        .post("init", json!({ "cwd": env.work_dir.to_string_lossy() }))
        .unwrap();
    let sid = init["session"].as_i64().unwrap();
    rpc.watch(Some(sid)).unwrap();

    rpc.send(Frame::new(
        "subscribe",
        "submit",
        json!({ "session": sid, "text": "start slow generation" }),
    ))
    .unwrap();

    // Wait until at least one streaming text chunk arrives, then interrupt.
    let _ = rpc
        .wait_for(
            |f| {
                f.kind == "stream" && f.payload.get("kind").and_then(|v| v.as_str()) == Some("text")
            },
            Duration::from_secs(5),
        )
        .unwrap();
    let _ = rpc.post("interrupt", json!({ "session": sid })).unwrap();

    // Wait for the interrupted turn to close cleanly.
    let _ = rpc
        .wait_for(
            |f| {
                f.kind == "stream"
                    && f.payload.get("ranges").is_some()
                    && f.payload.get("closed").and_then(|v| v.as_bool()) != Some(false)
            },
            Duration::from_secs(5),
        )
        .unwrap();

    // Next turn must succeed normally without hanging.
    let next_frames = rpc
        .submit_and_wait(sid, "follow up question", Duration::from_secs(10))
        .unwrap();
    let got_recovery = next_frames.iter().any(|f| {
        f.kind == "stream"
            && f.payload
                .get("text")
                .or_else(|| f.payload.get("content"))
                .or_else(|| f.payload.get("delta"))
                .and_then(|v| v.as_str())
                .is_some_and(|s| s.contains("recovered after interrupt"))
    });
    assert!(
        got_recovery,
        "expected recovery text in frames: {next_frames:?}"
    );
}

#[test]
fn compact_shortens_context_and_tracks_usage_cost() {
    let env = TestEnv::start("compact-usage").unwrap();
    for i in 1..=3 {
        env.gateway.push(MockReply::Text {
            thinking: None,
            content: format!("reply number {i} {}", "padding ".repeat(30)),
        });
    }
    // Compaction summary reply.
    env.gateway.push(MockReply::Text {
        thinking: None,
        content: "COMPACTED_SUMMARY_MARKER".to_string(),
    });
    // Post-compaction turn reply.
    env.gateway.push(MockReply::Text {
        thinking: None,
        content: "after compact reply".to_string(),
    });

    let rpc = env.rpc().unwrap();
    let init = rpc
        .post("init", json!({ "cwd": env.work_dir.to_string_lossy() }))
        .unwrap();
    let sid = init["session"].as_i64().unwrap();
    rpc.watch(Some(sid)).unwrap();

    for i in 1..=3 {
        rpc.submit_and_wait(sid, &format!("turn {i} question"), Duration::from_secs(10))
            .unwrap();
    }
    let before_compact_msgs = env.gateway.requests().last().unwrap().messages_len;

    // Trigger compaction with 0 retained blocks so old turns are folded into the summary.
    rpc.send(Frame::new(
        "subscribe",
        "compact",
        json!({ "session": sid, "retention": { "blocks": 0 } }),
    ))
    .unwrap();
    let _ = rpc
        .wait_for(
            |f| {
                f.kind == "stream"
                    && f.payload.get("ranges").is_some()
                    && f.payload.get("closed").and_then(|v| v.as_bool()) != Some(false)
            },
            Duration::from_secs(10),
        )
        .unwrap();

    // Send one more turn and verify the outbound gateway payload is shorter and carries the summary.
    rpc.submit_and_wait(sid, "after compact question", Duration::from_secs(10))
        .unwrap();
    let last_req = env.gateway.requests().pop().unwrap();
    assert!(
        last_req.messages_len < before_compact_msgs,
        "expected fewer messages after compact: before={before_compact_msgs}, after={}",
        last_req.messages_len
    );
    assert!(last_req.raw_body.contains("COMPACTED_SUMMARY_MARKER"));

    // Verify usage reports non-zero cost and token totals.
    let usage = rpc.call("usage", json!({ "session": sid })).unwrap();
    let usd = usage["usd"].as_f64().unwrap_or(0.0);
    assert!(usd > 0.0, "expected positive USD cost in usage: {usage}");
}
