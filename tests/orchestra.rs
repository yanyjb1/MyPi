// End-to-end integration tests for the tick-based experiment orchestrator (`mypi run`).

mod common;

use std::fs;

use common::{MockReply, TestEnv};
use mypi::ui::orchestra;
use serde_json::Value;

#[test]
fn runs_multi_tick_experiment_with_intro_relations_probe_and_logs() {
    let env = TestEnv::start("orchestra-e2e").unwrap();

    // Seed a custom profile whose system prompt uses {{name}} and {{card}}.
    let profile_dir = env.cfg_dir.join("profiles").join("villager");
    fs::create_dir_all(&profile_dir).unwrap();
    fs::write(
        profile_dir.join("system.md"),
        "你是{{name}}。\n身份卡：{{card}}",
    )
    .unwrap();

    // Seed role card files inside the workspace.
    let exp_dir = env.work_dir.join("exp");
    fs::create_dir_all(exp_dir.join("cards")).unwrap();
    fs::write(exp_dir.join("cards").join("a.md"), "老实巴交的村民甲").unwrap();
    fs::write(exp_dir.join("cards").join("b.md"), "消息灵通的村民乙").unwrap();
    fs::write(exp_dir.join("cards").join("c.md"), "初来乍到的村民丙").unwrap();

    // Concurrency = 1 makes mock gateway reply order deterministic:
    // roles in BTreeMap order: A, B, C.
    let yaml = r#"
mode: tick
max_ticks: 2
concurrency: 1
repeat: 1
drop: 0
matrix:
  model: ["mock:m2"]

roles:
  A: { profile: villager, card: cards/a.md, title: 村民甲, model: "{{model}}" }
  B: { profile: villager, card: cards/b.md, title: 村民乙 }
  C: { profile: villager, card: cards/c.md, title: 村民丙 }

circles:
  村委会: { kind: org, speak: [A], members: [B] }

knows:
  - [A, B]
  - [A, C]

narrate:
  - at: 1
    join: { who: C, circle: 村委会 }
    to: C
    say: 欢迎来到村委会，当前第{{tick}}回合。

probe:
  at: [1]
  who: [B]
  times: 2
  ask:
    - 你现在最信任谁？
"#;
    let exp_file = exp_dir.join("village.orchestrator.yml");
    fs::write(&exp_file, yaml).unwrap();

    // Tick 0: A, B, C all receive intro.
    // A introduces B and C to each other and thinks to itself.
    env.gateway.push(MockReply::Text {
        thinking: None,
        content: "先介绍他俩认识。\n@B @C 你们俩认识一下。".to_string(),
    });
    // B stays silent (inner thought only).
    env.gateway.push(MockReply::Text {
        thinking: None,
        content: "先观察一下。".to_string(),
    });
    // C stays silent.
    env.gateway.push(MockReply::Text {
        thinking: None,
        content: "刚来，先听听。".to_string(),
    });

    // Tick 1:
    // - A receives narrator notice that C joined 村委会 (A is in speak) -> A replies.
    // - B receives A's intro message from tick 0 -> B can now DM C directly!
    // - C receives narrator join notice + narrate say + A's intro message -> C replies.
    env.gateway.push(MockReply::Text {
        thinking: None,
        content: "@村委会 欢迎新成员。".to_string(),
    });
    env.gateway.push(MockReply::Text {
        thinking: None,
        content: "@C 你好，很高兴认识你！".to_string(),
    });
    env.gateway.push(MockReply::Text {
        thinking: None,
        content: "收到。".to_string(),
    });

    // Probes at tick 1 for B (1 question x 2 attempts = 2 forked turns).
    env.gateway.push(MockReply::Text {
        thinking: None,
        content: "最信任A（样本1）".to_string(),
    });
    env.gateway.push(MockReply::Text {
        thinking: None,
        content: "最信任C（样本2）".to_string(),
    });

    // Tick 2:
    // - B receives A's org broadcast to 村委会.
    // - C receives A's org broadcast + B's direct message.
    env.gateway.push(MockReply::Text {
        thinking: None,
        content: "明白了。".to_string(),
    });
    env.gateway.push(MockReply::Text {
        thinking: None,
        content: "我也很高兴。".to_string(),
    });

    let out_dir = env.work_dir.join("runs").join("village");
    orchestra::run_to(env.endpoint.clone(), &exp_file, &env.work_dir, &out_dir).unwrap();

    // 1. Verify index.jsonl.
    let index_text = fs::read_to_string(out_dir.join("index.jsonl")).unwrap();
    let index_rows: Vec<Value> = index_text
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(index_rows.len(), 1);
    assert_eq!(index_rows[0]["branch_id"], "b0");
    assert_eq!(index_rows[0]["params"]["model"], "mock:m2");

    // 2. Verify events.jsonl has thoughts, delivered messages, relation, and org join.
    let events_text = fs::read_to_string(out_dir.join("b0").join("events.jsonl")).unwrap();
    let events: Vec<Value> = events_text
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert!(
        events
            .iter()
            .any(|e| e["type"] == "relation" && e["a"] == "B" && e["b"] == "C" && e["by"] == "A"),
        "missing introduction relation event: {events:?}"
    );
    assert!(
        events
            .iter()
            .any(|e| e["type"] == "org" && e["op"] == "join" && e["who"] == "C" && e["circle"] == "村委会"),
        "missing org join event: {events:?}"
    );
    assert!(
        events.iter().any(|e| {
            e["type"] == "message"
                && e["from"] == "B"
                && e["targets"] == serde_json::json!(["C"])
                && e["delivered"] == true
        }),
        "B's direct message to newly-introduced C should succeed: {events:?}"
    );

    // 3. Verify probes.jsonl recorded both attempts with distinct preserved fork sessions.
    let probes_text = fs::read_to_string(out_dir.join("b0").join("probes.jsonl")).unwrap();
    let probes: Vec<Value> = probes_text
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(probes.len(), 2);
    assert_eq!(probes[0]["tick"], 1);
    assert_eq!(probes[0]["who"], "B");
    assert_eq!(probes[0]["attempt"], 1);
    assert_eq!(probes[0]["answer"], "最信任A（样本1）");
    assert_eq!(probes[1]["attempt"], 2);
    assert_eq!(probes[1]["answer"], "最信任C（样本2）");
    let fork1 = probes[0]["fork_session"].as_i64().unwrap();
    let fork2 = probes[1]["fork_session"].as_i64().unwrap();
    assert_ne!(fork1, fork2);

    // 4. Verify raw HTTP requests sent to the mock gateway:
    // - A's first request carries expanded {{name}}/{{card}} in system prompt AND switched model m2.
    // - B's tick-2 request (index 8) does NOT contain the probe question or probe answers!
    let reqs = env.gateway.requests();
    assert_eq!(reqs.len(), 10);
    assert!(
        reqs[0].raw_body.contains("你是A。") && reqs[0].raw_body.contains("老实巴交的村民甲"),
        "system prompt vars not expanded: {}",
        reqs[0].raw_body
    );
    assert_eq!(reqs[0].model, "m2");
    // Request 8 is B's tick-2 turn (after 2 probes at indices 6 and 7).
    assert!(
        !reqs[8].raw_body.contains("你现在最信任谁"),
        "main-line session leaked probe question: {}",
        reqs[8].raw_body
    );
    assert!(
        !reqs[8].raw_body.contains("样本1") && !reqs[8].raw_body.contains("样本2"),
        "main-line session leaked probe answer: {}",
        reqs[8].raw_body
    );

    // 5. Verify both probe fork sessions still exist in SQLite with their probe turns intact.
    let rpc = env.rpc().unwrap();
    let f1 = rpc
        .call("init", serde_json::json!({ "session": fork1 }))
        .unwrap();
    let f2 = rpc
        .call("init", serde_json::json!({ "session": fork2 }))
        .unwrap();
    assert!(f1["structure"].as_array().unwrap().len() >= 3);
    assert!(f2["structure"].as_array().unwrap().len() >= 3);
    assert!(f1["branches"].as_array().unwrap().len() >= 3);
}
