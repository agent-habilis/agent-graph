//! Drives `agent-graph mcp` over stdio, as a harness does.

use std::fs;
use std::path::Path;
use std::process::Command;

use rmcp::model::{CallToolRequestParams, CallToolResult, GetPromptRequestParams};
use rmcp::service::RunningService;
use rmcp::transport::TokioChildProcess;
use rmcp::{RoleClient, ServiceExt};
use serde_json::{Value, json};
use tempfile::TempDir;

const BIN: &str = env!("CARGO_BIN_EXE_agent-graph");
/// Above the pids that macOS and Linux give.
const PID: &str = "4100001000";

async fn connect(cwd: &Path, pid: &str) -> RunningService<RoleClient, ()> {
    let mut command = tokio::process::Command::new(BIN);
    command
        .args(["mcp", "--session-pid", pid])
        .current_dir(cwd)
        // No agent-gossip on this PATH, so no call reaches a gossip of the machine.
        .env("PATH", "/usr/bin")
        .env("HOME", cwd);
    ().serve(TokioChildProcess::new(command).unwrap())
        .await
        .unwrap()
}

async fn call(
    client: &RunningService<RoleClient, ()>,
    tool: &'static str,
    args: Value,
) -> (bool, String) {
    let params = CallToolRequestParams::new(tool).with_arguments(args.as_object().unwrap().clone());
    let result: CallToolResult = client.call_tool(params).await.unwrap();
    let value = serde_json::to_value(&result).unwrap();
    let text = value["content"][0]["text"].as_str().unwrap().to_string();
    (result.is_error == Some(true), text)
}

#[tokio::test]
#[expect(
    clippy::shadow_unrelated,
    reason = "each call has its own (failed, text)"
)]
async fn a_harness_finds_and_loads_graphs_over_stdio() {
    let tmp = TempDir::new().unwrap();
    let project = tmp.path().canonicalize().unwrap();
    let client = connect(&project, PID).await;

    let info = client.peer_info().unwrap();
    let instructions = info.instructions.clone().unwrap();
    let printed = Command::new(BIN)
        .args(["mcp", "--instructions"])
        .output()
        .unwrap();
    assert_eq!(instructions.as_bytes(), printed.stdout);
    assert_eq!(client.list_all_tools().await.unwrap().len(), 14);
    let prompts = client.list_all_prompts().await.unwrap();
    let mut names: Vec<&str> = prompts.iter().map(|prompt| prompt.name.as_str()).collect();
    names.sort_unstable();
    assert_eq!(names, ["down", "invite", "topology", "up"]);
    let args = json!({"graph": "pair", "name": "mine"});
    let prompt = client
        .get_prompt(
            GetPromptRequestParams::new("up").with_arguments(args.as_object().unwrap().clone()),
        )
        .await
        .unwrap();
    let prompt = serde_json::to_string(&prompt).unwrap();
    assert!(
        prompt.contains("graph pair with the name mine with graph_up"),
        "{prompt}"
    );

    let (failed, text) = call(&client, "graph_list", json!({})).await;
    assert!(!failed && text.contains("none"), "{text}");
    let (failed, text) = call(&client, "graph_init", json!({"dir": project})).await;
    assert!(!failed && text.contains("graphs/squad1/index.md"), "{text}");
    let (_, text) = call(&client, "graph_list", json!({})).await;
    assert!(
        text.contains("squad1\t") && text.contains("advisor\t"),
        "{text}"
    );
    let (_, text) = call(&client, "graph_show", json!({"graph": "pair"})).await;
    assert!(
        text.contains("worker\tpair/worker\tlead\t1\tsonnet"),
        "{text}"
    );
    assert_eq!(
        call(&client, "graph_lint", json!({})).await,
        (false, "no errors".to_string())
    );

    let state = Path::new("/tmp/agent-graph").join(format!("{PID}.json"));
    let (failed, text) = call(&client, "node_up", json!({"node": "worker"})).await;
    assert!(!failed && text.contains("## Boundaries"), "{text}");
    assert!(state.exists());
    call(&client, "node_down", json!({})).await;
    assert!(!state.exists());

    let (failed, text) = call(&client, "graph_up", json!({"graph": "pair"})).await;
    assert!(
        failed && text.contains("agent-gossip is not installed"),
        "{text}"
    );
    let (failed, text) = call(&client, "graph_list", json!({"dir": "relative"})).await;
    assert!(failed && text.contains("absolute"), "{text}");

    client.cancel().await.unwrap();
}

#[tokio::test]
async fn a_node_of_a_graph_is_not_left_or_replaced_by_the_standalone_node_tools() {
    let tmp = TempDir::new().unwrap();
    let project = tmp.path().canonicalize().unwrap();
    let pid = "4100001001";
    let client = connect(&project, pid).await;
    call(&client, "graph_init", json!({"dir": project})).await;
    let state = Path::new("/tmp/agent-graph").join(format!("{pid}.json"));
    fs::create_dir_all(state.parent().unwrap()).unwrap();
    let record = r#"{"graph":"pair","node":"worker","pid":4100001001}"#;
    fs::write(&state, record).unwrap();

    let up = call(&client, "node_up", json!({"node": "worker"})).await;
    let down = call(&client, "node_down", json!({})).await;

    let kept = fs::read_to_string(&state);
    let _ = fs::remove_file(&state);
    for (failed, text) in [up, down] {
        assert!(failed && text.contains("graph_leave"), "{text}");
    }
    assert_eq!(kept.unwrap(), record);
    client.cancel().await.unwrap();
}
