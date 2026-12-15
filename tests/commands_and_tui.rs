// End-to-end behavioral tests for slash commands, /cd persistence, dual-client sync, shortcuts, and HTTP 500 recovery.

mod common;

use std::time::Duration;

use common::{MockReply, TestEnv};
use mypi::ui::tui::action::{KeyCode, Mods};
use serde_json::json;

#[test]
fn session_commands_name_new_resume_and_switch_model() {
    let env = TestEnv::start("commands").unwrap();
    env.gateway.push(MockReply::Text {
        thinking: None,
        content: "m1 reply".to_string(),
    });
    env.gateway.push(MockReply::Text {
        thinking: None,
        content: "m2 reply".to_string(),
    });

    let mut tui = env.open_tui(None).unwrap();
    tui.run_turn("hello m1", Duration::from_secs(10)).unwrap();
    let sid1 = tui.attached.unwrap();

    // Rename session and verify via RPC metadata.
    tui.send_line("/name alpha-session");
    let rpc = env.rpc().unwrap();
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    let mut renamed = false;
    while std::time::Instant::now() < deadline {
        let meta = rpc.call("meta", json!({ "session": sid1 })).unwrap();
        if meta["name"].as_str() == Some("alpha-session") {
            renamed = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(renamed, "/name did not persist session name");

    // Switch model to mock:m2 and verify the outbound gateway request uses `m2`.
    tui.send_line("/switch mock:m2");
    tui.run_turn("hello m2", Duration::from_secs(10)).unwrap();
    let reqs = env.gateway.requests();
    assert_eq!(reqs.len(), 2);
    assert_eq!(reqs[0].model, "m1");
    assert_eq!(reqs[1].model, "m2");

    // /new detaches to a fresh empty session; sending a turn creates a distinct session id.
    env.gateway.push(MockReply::Text {
        thinking: None,
        content: "second session reply".to_string(),
    });
    tui.send_line("/new");
    tui.run_turn("brand new session", Duration::from_secs(10))
        .unwrap();
    let sid2 = tui.attached.unwrap();
    assert_ne!(sid1, sid2, "/new should start a new session id");
    tui.quit();
}

#[test]
fn cd_changes_shell_cwd_and_persists_across_reconnect() {
    let env = TestEnv::start("cd-persist").unwrap();
    let sub = env.work_dir.join("sub_project");
    std::fs::create_dir_all(&sub).unwrap();
    std::fs::write(sub.join("MARKER_IN_SUB.txt"), "found").unwrap();

    env.gateway.push(MockReply::ToolCall {
        thinking: None,
        call_id: "c_ls_sub".to_string(),
        name: "shell".to_string(),
        args: json!({
            "command": "ls",
            "intent": "list cwd"
        }),
    });
    env.gateway.push(MockReply::Text {
        thinking: None,
        content: "checked sub dir".to_string(),
    });

    let rpc = env.rpc().unwrap();
    let sid = rpc
        .post("init", json!({ "cwd": env.work_dir.to_string_lossy() }))
        .unwrap()["session"]
        .as_i64()
        .unwrap();
    rpc.watch(Some(sid)).unwrap();

    // Change cwd to sub_project.
    rpc.post_meta(
        "cwd",
        json!({ "session": sid, "path": sub.to_string_lossy() }),
    )
    .unwrap();

    let frames = rpc
        .submit_and_wait(
            sid,
            "list files in current directory",
            Duration::from_secs(10),
        )
        .unwrap();
    let saw_marker = frames.iter().any(|f| {
        f.kind == "stream"
            && f.payload.get("kind").and_then(|v| v.as_str()) == Some("tool_end")
            && f.payload.to_string().contains("MARKER_IN_SUB.txt")
    });
    assert!(
        saw_marker,
        "shell did not execute inside /cd target dir: {frames:?}"
    );

    // Reconnect with a fresh client and verify meta.cwd still points to sub_project.
    let rpc2 = env.rpc().unwrap();
    let meta = rpc2.call("meta", json!({ "session": sid })).unwrap();
    assert!(
        meta["cwd"]
            .as_str()
            .is_some_and(|p| p.ends_with("sub_project")),
        "cwd did not persist: {meta}"
    );
}

#[test]
fn dual_clients_receive_live_sync_signals_and_stream() {
    let env = TestEnv::start("dual-sync").unwrap();
    env.gateway.push(MockReply::Text {
        thinking: None,
        content: "broadcast-to-both-clients".to_string(),
    });

    let writer = env.rpc().unwrap();
    let watcher = env.rpc().unwrap();
    let sid = writer
        .post("init", json!({ "cwd": env.work_dir.to_string_lossy() }))
        .unwrap()["session"]
        .as_i64()
        .unwrap();
    writer.watch(Some(sid)).unwrap();
    watcher.watch(Some(sid)).unwrap();

    // Writer renames the session -> watcher must receive a live signal frame.
    writer
        .post_meta("name", json!({ "session": sid, "name": "synced-name" }))
        .unwrap();
    let sig = watcher
        .wait_for(
            |f| {
                f.kind == "stream"
                    && f.name == "signal"
                    && f.payload.get("signal").and_then(|v| v.as_str()) == Some("name")
            },
            Duration::from_secs(5),
        )
        .unwrap();
    assert_eq!(sig.payload["name"].as_str(), Some("synced-name"));

    // Writer submits a turn -> watcher must receive the live assistant output and closing receipt.
    writer
        .submit_and_wait(sid, "hello from writer", Duration::from_secs(10))
        .unwrap();
    let watcher_frames = watcher.drain();
    assert!(
        watcher_frames
            .iter()
            .any(|f| f.payload.to_string().contains("broadcast-to-both-clients")),
        "watcher missed live stream broadcast: {watcher_frames:?}"
    );
}

#[test]
fn tui_shortcuts_and_gateway_http_500_recovery() {
    let env = TestEnv::start("shortcuts-500").unwrap();
    // 1. Turn with thinking + tool output so Ctrl+T and Ctrl+O have real blocks to toggle.
    env.gateway.push(MockReply::ToolCall {
        thinking: Some("secret-thinking-body".to_string()),
        call_id: "c_short".to_string(),
        name: "shell".to_string(),
        args: json!({
            "command": "echo TOOL_BODY_SECRET",
            "intent": "short echo"
        }),
    });
    env.gateway.push(MockReply::Text {
        thinking: None,
        content: "shortcuts turn done".to_string(),
    });
    // 2. Next request fails with HTTP 500 -> server must report error cleanly and stay alive.
    env.gateway.push(MockReply::HttpError {
        status: 500,
        body: r#"{"error":{"message":"upstream overloaded"}}"#.to_string(),
    });
    // 3. Subsequent request succeeds normally.
    env.gateway.push(MockReply::Text {
        thinking: None,
        content: "back-to-normal-after-500".to_string(),
    });

    let mut tui = env.open_tui(None).unwrap();
    tui.run_turn("run tool with thinking", Duration::from_secs(15))
        .unwrap();

    // Toggle Ctrl+T and Ctrl+O without panicking.
    let ctrl = Mods {
        ctrl: true,
        alt: false,
        shift: false,
    };
    tui.send_key(KeyCode::Char('t'), ctrl);
    let _ = tui
        .wait_screen_contains("secret-thinking-body", Duration::from_secs(3))
        .unwrap();
    tui.send_key(KeyCode::Char('t'), ctrl);
    tui.send_key(KeyCode::Char('o'), ctrl);
    tui.send_key(KeyCode::Char('o'), ctrl);

    // Trigger HTTP 500 turn; it should settle cleanly without crashing server or TUI.
    let _ = tui.run_turn("trigger 500", Duration::from_secs(10));

    // Next turn must recover completely.
    tui.run_turn("recover now", Duration::from_secs(10))
        .unwrap();
    let screen = tui
        .wait_screen_contains("back-to-normal-after-500", Duration::from_secs(5))
        .unwrap();
    assert!(screen.contains("back-to-normal-after-500"));
    tui.quit();
}
