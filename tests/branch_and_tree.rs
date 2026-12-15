// End-to-end behavioral tests for session branching, rewind/prune, shared-block GC, branch usage, and TUI /tree interaction.

mod common;

use std::time::Duration;

use common::{MockReply, TestEnv};
use mypi::ui::tui::action::{KeyCode, Mods};
use serde_json::{Value, json};

fn extract_turns(init_payload: &Value) -> Vec<(i64, Vec<[i64; 2]>)> {
    init_payload["structure"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| {
            let turn = t["turn"].as_i64().unwrap();
            let ranges = t["ranges"]
                .as_array()
                .unwrap()
                .iter()
                .map(|r| [r[0].as_i64().unwrap(), r[1].as_i64().unwrap()])
                .collect();
            (turn, ranges)
        })
        .collect()
}

#[test]
fn fork_rewind_shares_prefix_and_gc_only_sweeps_unreferenced_blocks() {
    let env = TestEnv::start("branch-gc").unwrap();
    env.gateway.push(MockReply::Text {
        thinking: None,
        content: "answer-one".to_string(),
    });
    env.gateway.push(MockReply::Text {
        thinking: None,
        content: "answer-two".to_string(),
    });
    env.gateway.push(MockReply::Text {
        thinking: None,
        content: "answer-branch-two".to_string(),
    });

    let rpc = env.rpc().unwrap();
    let root = rpc
        .post("init", json!({ "cwd": env.work_dir.to_string_lossy() }))
        .unwrap()["session"]
        .as_i64()
        .unwrap();
    rpc.watch(Some(root)).unwrap();
    rpc.submit_and_wait(root, "question-one", Duration::from_secs(10))
        .unwrap();
    rpc.submit_and_wait(root, "question-two", Duration::from_secs(10))
        .unwrap();

    let root_init = rpc.call("init", json!({ "session": root })).unwrap();
    let turns = extract_turns(&root_init);
    assert_eq!(turns.len(), 2);
    let t1_range = turns[0].1[0];
    let (t2_id, t2_first_block) = (turns[1].0, turns[1].1[0][0]);

    // Fork at the start of turn 2 (pruneOnRewind=false): root keeps 2 turns, new branch keeps turn 1.
    let rewind = rpc
        .post_meta(
            "rewind",
            json!({ "session": root, "turn": t2_id, "block": t2_first_block }),
        )
        .unwrap();
    let branch = rewind["session"].as_i64().unwrap();
    assert_ne!(branch, root);

    // Continue chatting on the new branch.
    rpc.watch(Some(branch)).unwrap();
    rpc.submit_and_wait(branch, "question-branch-two", Duration::from_secs(10))
        .unwrap();

    let branch_init = rpc.call("init", json!({ "session": branch })).unwrap();
    assert_eq!(branch_init["branches"].as_array().unwrap().len(), 2);
    assert_eq!(extract_turns(&branch_init).len(), 2);

    // Delete the leaf branch only: root and shared turn-1 blocks must remain intact!
    rpc.post("delete", json!({ "session": branch })).unwrap();
    let blocks_after_branch_del = rpc
        .call("blocks", json!({ "session": root, "ranges": [t1_range] }))
        .unwrap();
    let surviving = blocks_after_branch_del["blocks"].as_array().unwrap();
    assert!(
        surviving
            .iter()
            .any(|b| b.to_string().contains("answer-one")),
        "shared turn-1 block was wrongly swept when deleting leaf branch: {surviving:?}"
    );

    // Delete root: the whole tree is gone from sessions list.
    rpc.post("delete", json!({ "session": root })).unwrap();
    let sessions = rpc.call("sessions", json!({})).unwrap();
    let rows = sessions["rows"].as_array().unwrap();
    assert!(
        !rows
            .iter()
            .any(|r| r["id"].as_i64() == Some(root) || r["id"].as_i64() == Some(branch)),
        "deleted branches still present: {rows:?}"
    );
}

#[test]
fn root_fork_and_prune_at_first_block() {
    let env = TestEnv::start("root-fork-prune").unwrap();
    env.gateway.push(MockReply::Text {
        thinking: None,
        content: "first-reply".to_string(),
    });

    let rpc = env.rpc().unwrap();
    let root = rpc
        .post("init", json!({ "cwd": env.work_dir.to_string_lossy() }))
        .unwrap()["session"]
        .as_i64()
        .unwrap();
    rpc.watch(Some(root)).unwrap();
    rpc.submit_and_wait(root, "first-question", Duration::from_secs(10))
        .unwrap();

    let init = rpc.call("init", json!({ "session": root })).unwrap();
    let turns = extract_turns(&init);
    let (t1_id, first_block) = (turns[0].0, turns[0].1[0][0]);

    // Fork at block 0 -> empty history branch with parent = root.
    let forked = rpc
        .post_meta(
            "rewind",
            json!({ "session": root, "turn": t1_id, "block": first_block }),
        )
        .unwrap()["session"]
        .as_i64()
        .unwrap();
    assert_ne!(forked, root);
    let forked_init = rpc.call("init", json!({ "session": forked })).unwrap();
    assert!(extract_turns(&forked_init).is_empty());

    // Prune at block 0 when pruneOnRewind=true -> stays on root with empty history.
    let prune_env = TestEnv::start_with_prune("root-prune", true).unwrap();
    prune_env.gateway.push(MockReply::Text {
        thinking: None,
        content: "prune-reply".to_string(),
    });
    let prpc = prune_env.rpc().unwrap();
    let proot = prpc
        .post(
            "init",
            json!({ "cwd": prune_env.work_dir.to_string_lossy() }),
        )
        .unwrap()["session"]
        .as_i64()
        .unwrap();
    prpc.watch(Some(proot)).unwrap();
    prpc.submit_and_wait(proot, "prune-question", Duration::from_secs(10))
        .unwrap();
    let pinit = prpc.call("init", json!({ "session": proot })).unwrap();
    let pturns = extract_turns(&pinit);
    let pruned = prpc
        .post_meta(
            "rewind",
            json!({ "session": proot, "turn": pturns[0].0, "block": pturns[0].1[0][0] }),
        )
        .unwrap()["session"]
        .as_i64()
        .unwrap();
    assert_eq!(pruned, proot);
    let root_after = prpc.call("init", json!({ "session": proot })).unwrap();
    assert!(extract_turns(&root_after).is_empty());
}

#[test]
fn usage_cost_survives_switching_to_old_branch() {
    let env = TestEnv::start("branch-usage").unwrap();
    env.gateway.push(MockReply::Text {
        thinking: None,
        content: "turn-1-ok".to_string(),
    });
    env.gateway.push(MockReply::Text {
        thinking: None,
        content: "turn-2-ok".to_string(),
    });

    let rpc = env.rpc().unwrap();
    let root = rpc
        .post("init", json!({ "cwd": env.work_dir.to_string_lossy() }))
        .unwrap()["session"]
        .as_i64()
        .unwrap();
    rpc.watch(Some(root)).unwrap();
    rpc.submit_and_wait(root, "u1", Duration::from_secs(10))
        .unwrap();
    rpc.submit_and_wait(root, "u2", Duration::from_secs(10))
        .unwrap();

    let init = rpc.call("init", json!({ "session": root })).unwrap();
    let turns = extract_turns(&init);
    let branch = rpc
        .post_meta(
            "rewind",
            json!({ "session": root, "turn": turns[1].0, "block": turns[1].1[0][0] }),
        )
        .unwrap()["session"]
        .as_i64()
        .unwrap();

    // Switching to the older forked branch must still report non-zero billed cost from shared history.
    let usage = rpc.call("usage", json!({ "session": branch })).unwrap();
    let usd = usage["usd"].as_f64().unwrap_or(0.0);
    assert!(usd > 0.0, "old branch usage USD should remain > 0: {usage}");
}

#[test]
fn tui_tree_merges_tools_keeps_selection_across_filter_and_toggles_user_expand() {
    let env = TestEnv::start("tui-tree").unwrap();
    env.gateway.push(MockReply::ToolCall {
        thinking: None,
        call_id: "c_tree_sh".to_string(),
        name: "shell".to_string(),
        args: json!({
            "command": "echo TREE_TOOL_OK",
            "intent": "check tree row"
        }),
    });
    env.gateway.push(MockReply::Text {
        thinking: None,
        content: "tree turn complete".to_string(),
    });

    let mut tui = env.open_tui(None).unwrap();
    tui.run_turn(
        "firstline-marker\nsecondline-hidden-until-expand",
        Duration::from_secs(15),
    )
    .unwrap();

    // Open TreeZone via double Esc.
    tui.send_key(KeyCode::Esc, Mods::default());
    tui.send_key(KeyCode::Esc, Mods::default());
    let tree_screen = tui
        .wait_screen_contains("shell check tree row ok", Duration::from_secs(5))
        .unwrap();
    // Paired tool_call + tool_result must merge into one row (no standalone `tool_result:` line).
    assert!(
        !tree_screen.contains("tool_result:"),
        "tool_result should be merged into tool_call row:\n{tree_screen}"
    );
    // User message initially shows first line only (second line collapsed).
    assert!(tree_screen.contains("firstline-marker"));
    assert!(
        !tree_screen.contains("secondline-hidden-until-expand"),
        "user second line should be collapsed initially:\n{tree_screen}"
    );

    // Toggle Tab (user-only filter) so the user row is selected, then expand it with Ctrl+O.
    tui.send_key(KeyCode::Tab, Mods::default());
    tui.send_key(
        KeyCode::Char('o'),
        Mods {
            ctrl: true,
            alt: false,
            shift: false,
        },
    );
    let expanded = tui
        .wait_screen_contains("secondline-hidden-until-expand", Duration::from_secs(3))
        .unwrap();
    assert!(expanded.contains("firstline-marker"));

    // Press Tab again to return to all-blocks view: the selected user row stays expanded and visible.
    tui.send_key(KeyCode::Tab, Mods::default());
    let after_tab = tui
        .wait_screen_contains("shell check tree row ok", Duration::from_secs(3))
        .unwrap();
    assert!(after_tab.contains("secondline-hidden-until-expand"));

    // Press Ctrl+O again to collapse back to single line.
    tui.send_key(
        KeyCode::Char('o'),
        Mods {
            ctrl: true,
            alt: false,
            shift: false,
        },
    );
    tui.drain_and_render();
    assert!(!tui.screen_text().contains("secondline-hidden-until-expand"));

    tui.send_key(KeyCode::Esc, Mods::default());
    tui.quit();
}
