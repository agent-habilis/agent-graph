use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use tempfile::TempDir;

const GRAPH: &str = r#"---
type: Graph
description: d
scope: branch
---

```mermaid
flowchart LR
  subgraph squad
    lead(("lead")):::lead
    worker(("worker"))
    lead assign@-->|"assign a part"| worker
    worker result@-->|"part result"| lead
  end
  outside[["user or other graph"]]
  outside external@<--> lead
```
"#;

const LEAD: &str = "---\ntype: Node\ndescription: l\nmodel: opus\n---\n";
const WORKER: &str = "---\ntype: Node\ndescription: w\ncount: 2\nmodel: sonnet\n---\n";

struct Graph {
    _tmp: TempDir,
    root: PathBuf,
    home: PathBuf,
    hash: String,
}

fn write(path: &Path, content: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn write_graph(dir: &Path, graph: &str) {
    write(&dir.join("index.md"), graph);
    write(&dir.join("nodes/lead/index.md"), LEAD);
    write(&dir.join("nodes/worker/index.md"), WORKER);
}

fn run_in(cwd: &Path, home: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_agent-graph"))
        .args(args)
        .current_dir(cwd)
        .env("HOME", home)
        .output()
        .unwrap()
}

fn stdout(out: &Output) -> String {
    String::from_utf8(out.stdout.clone()).unwrap()
}

fn stderr(out: &Output) -> String {
    String::from_utf8(out.stderr.clone()).unwrap()
}

/// A project with the graph `squad` in `.agent-graph/graphs/`, and an empty home.
fn graph_with(graph: &str) -> Graph {
    let tmp = TempDir::new().unwrap();
    let base = tmp.path().canonicalize().unwrap();
    let root = base.join("project");
    let home = base.join("home");
    fs::create_dir_all(&home).unwrap();
    write_graph(&root.join(".agent-graph/graphs/squad"), graph);
    let out = run_in(&root, &home, &["graph", "hash", "squad"]);
    let hash = stdout(&out).trim().to_string();
    Graph {
        _tmp: tmp,
        root,
        home,
        hash,
    }
}

fn graph() -> Graph {
    graph_with(GRAPH)
}

const ANN_KEY: &str = "aa01";
const DEE_KEY: &str = "dd04";

const ANN: &str = r#""aa01":{"nickname":"ann","model":"claude-opus-5-5","harness":"Claude Code","status":"busy","instance":"squad@main","graph":"squad","hash":"HASH","node":"lead"}"#;
const BOB: &str = r#""bb02":{"nickname":"bob","model":"claude-sonnet-5","status":"busy","instance":"squad@main","graph":"squad","hash":"HASH","node":"worker","invited_by":"ann"}"#;
const CY: &str = r#""cc03":{"nickname":"cy","model":"GPT-6","status":"idle","instance":"squad@main","graph":"squad","hash":"HASH","node":"worker","invited_by":"ann"}"#;
const DEE: &str = r#""dd04":{"nickname":"dee","model":"claude-opus-5-5","status":"idle"}"#;

const ROSTER: &str = r#"{"ok":true,"peer_count":4,"peers":[
  {"nickname":"bob","pubkey":"bb02","quiet":false,"last_seen_secs_ago":3},
  {"nickname":"cy","pubkey":"cc03","quiet":true,"last_seen_secs_ago":90},
  {"nickname":"dee","pubkey":"dd04","quiet":false,"last_seen_secs_ago":1}
]}"#;

/// The output of `agent-gossip meta get` with these entries, and the hash of
/// the squad graph for `HASH`.
fn meta_of(graph: &Graph, entries: &[&str]) -> String {
    format!(
        r#"{{"ok":true,"document":{{{}}},"absent":[]}}"#,
        entries.join(",")
    )
    .replace("HASH", &graph.hash)
}

fn meta(graph: &Graph) -> String {
    meta_of(graph, &[ANN, BOB, CY, DEE])
}

/// `meta` with the entry of `dee` replaced by `entry`.
fn meta_with_dee(graph: &Graph, entry: &str) -> String {
    meta_of(
        graph,
        &[
            ANN,
            BOB,
            CY,
            &format!(r#""dd04":{{"nickname":"dee",{}"#, &entry[1..]),
        ],
    )
}

/// Write the gossip files and run `graph topology` with them, and with `args` after
/// them.
fn run_topology(graph: &Graph, meta: &str, roster: &str, args: &[&str]) -> Output {
    let dir = graph.root.join("gossip");
    write(&dir.join("meta.json"), meta);
    write(&dir.join("peers.json"), roster);
    let files = [
        "--meta",
        dir.join("meta.json").to_str().unwrap(),
        "--peers",
        dir.join("peers.json").to_str().unwrap(),
    ]
    .map(str::to_string);
    let mut all: Vec<&str> = vec!["graph", "topology"];
    all.extend(files.iter().map(String::as_str));
    all.extend(args);
    run_in(&graph.root, &graph.home, &all)
}

/// `run_topology` with `--mermaid`.
fn topology(graph: &Graph, meta: &str, roster: &str, args: &[&str]) -> Output {
    let mut all = vec!["--mermaid"];
    all.extend(args);
    run_topology(graph, meta, roster, &all)
}

#[test]
fn graph_topology_draws_each_peer_in_a_graph_box_with_its_edges() {
    let graph = graph();

    let out = topology(&graph, &meta(&graph), ROSTER, &["--me", ANN_KEY]);

    assert!(out.status.success(), "{}", stderr(&out));
    let short = &graph.hash[..6];
    assert_eq!(
        stdout(&out),
        format!(
            "flowchart TD\n\
             \x20 outside[user or other graph]\n\
             \x20 subgraph \"squad@main · 3 peers · {short}\"\n\
             \x20   squad_main__lead__aa01(lead · ann ← you · claude-opus-5-5 · busy)\n\
             \x20   squad_main__worker__bb02[worker · bob · claude-sonnet-5 · busy]\n\
             \x20   squad_main__worker__cc03[worker · cy · GPT-6 · idle ⚠]\n\
             \x20 end\n\
             \x20 squad_main__lead__aa01 -->|assign a part| squad_main__worker__bb02\n\
             \x20 squad_main__lead__aa01 -->|assign a part| squad_main__worker__cc03\n\
             \x20 squad_main__worker__bb02 -->|part result| squad_main__lead__aa01\n\
             \x20 squad_main__worker__cc03 -->|part result| squad_main__lead__aa01\n\
             \x20 outside ---|external| squad_main__lead__aa01\n"
        )
    );
    assert_eq!(
        stderr(&out),
        "warning: worker · cy · model GPT-6 does not match sonnet\n\
         warning: worker · cy · quiet\n"
    );
}

#[test]
fn graph_topology_output_does_not_depend_on_the_key_order_of_the_input() {
    let graph = graph();
    let reordered = r#"{"absent":[],"document":{
      "dd04":{"nickname":"dee","status":"idle","model":"claude-opus-5-5"},
      "cc03":{"nickname":"cy","invited_by":"ann","node":"worker","hash":"HASH","graph":"squad","instance":"squad@main","status":"idle","model":"GPT-6"},
      "bb02":{"nickname":"bob","invited_by":"ann","node":"worker","hash":"HASH","graph":"squad","instance":"squad@main","status":"busy","model":"claude-sonnet-5"},
      "aa01":{"nickname":"ann","node":"lead","hash":"HASH","graph":"squad","instance":"squad@main","status":"busy","harness":"Claude Code","model":"claude-opus-5-5"}
    },"ok":true}"#
        .replace("HASH", &graph.hash);
    let roster = r#"{"peers":[
      {"last_seen_secs_ago":1,"quiet":false,"nickname":"dee","pubkey":"dd04"},
      {"last_seen_secs_ago":90,"quiet":true,"nickname":"cy","pubkey":"cc03"},
      {"last_seen_secs_ago":3,"quiet":false,"nickname":"bob","pubkey":"bb02"}
    ],"peer_count":4,"ok":true}"#;

    let first = topology(&graph, &meta(&graph), ROSTER, &["--me", ANN_KEY]);
    let second = topology(&graph, &reordered, roster, &["--me", ANN_KEY]);

    assert_eq!(stdout(&first), stdout(&second));
    assert_eq!(stderr(&first), stderr(&second));
}

#[test]
fn graph_topology_does_not_draw_open_places_and_warns() {
    let graph = graph();
    let meta = meta_of(
        &graph,
        &[ANN, BOB, r#""cy":{"model":"GPT-6","status":"idle"}"#, DEE],
    );

    let out = topology(&graph, &meta, ROSTER, &["--me", ANN_KEY]);

    assert!(out.status.success(), "{}", stderr(&out));
    let text = stdout(&out);
    assert!(text.contains("squad@main · 2 peers ·"), "{text}");
    assert!(!text.contains("__cc03"), "{text}");
    assert_eq!(stderr(&out), "warning: worker · 1 open place\n");
}

#[test]
fn graph_topology_does_not_warn_on_more_peers_than_count() {
    let graph = graph();
    let meta = meta_with_dee(
        &graph,
        &format!(
            r#"{{"model":"claude-sonnet-5","status":"busy","instance":"squad@main","graph":"squad","hash":"{}","node":"worker","invited_by":"bob"}}"#,
            graph.hash
        ),
    );

    let out = topology(&graph, &meta, ROSTER, &["--me", ANN_KEY]);

    assert!(out.status.success(), "{}", stderr(&out));
    let text = stdout(&out);
    assert!(text.contains("squad@main · 4 peers ·"), "{text}");
    assert!(
        text.contains("squad_main__worker__dd04[worker · dee ·"),
        "{text}"
    );
    assert_eq!(
        stderr(&out),
        "warning: worker · cy · model GPT-6 does not match sonnet\n\
         warning: worker · cy · quiet\n"
    );
}

#[test]
fn graph_topology_does_not_count_an_absent_peer() {
    let graph = graph();
    let meta = meta(&graph).replace(r#""absent":[]"#, r#""absent":["cc03"]"#);
    assert!(meta.contains(r#""absent":["cc03"]"#));

    let out = topology(&graph, &meta, ROSTER, &["--me", ANN_KEY]);

    assert!(out.status.success(), "{}", stderr(&out));
    let text = stdout(&out);
    assert!(!text.contains("__cc03"), "{text}");
    assert!(text.contains("squad@main · 2 peers ·"), "{text}");
    assert_eq!(stderr(&out), "warning: worker · 1 open place\n");
}

#[test]
fn graph_topology_warns_on_a_gone_peer() {
    let graph = graph();
    let roster = ROSTER.replace(
        r#"{"nickname":"bob","pubkey":"bb02","quiet":false,"last_seen_secs_ago":3},"#,
        "",
    );

    let out = topology(&graph, &meta(&graph), &roster, &["--me", ANN_KEY]);

    assert!(out.status.success(), "{}", stderr(&out));
    assert!(
        stdout(&out).contains("squad_main__worker__bb02[worker · bob · claude-sonnet-5 · busy ⚠]")
    );
    assert_eq!(
        stderr(&out),
        "warning: worker · bob · gone from the roster\n\
         warning: worker · cy · model GPT-6 does not match sonnet\n\
         warning: worker · cy · quiet\n"
    );
}

#[test]
fn graph_topology_warns_on_a_partial_entry_and_does_not_draw_it() {
    let graph = graph();
    let meta = meta_with_dee(
        &graph,
        &format!(
            r#"{{"model":"claude-sonnet-5","status":"busy","instance":"squad@main","graph":"squad","hash":"{}","invited_by":"ann"}}"#,
            graph.hash
        ),
    );

    let out = topology(&graph, &meta, ROSTER, &["--me", ANN_KEY]);

    assert!(out.status.success(), "{}", stderr(&out));
    assert!(!stdout(&out).contains("__dd04"), "{}", stdout(&out));
    assert!(
        stderr(&out).contains("warning: squad@main · dee · meta has no node\n"),
        "{}",
        stderr(&out)
    );
}

#[test]
fn graph_topology_warns_on_a_peer_in_a_node_that_the_graph_does_not_have() {
    let graph = graph();
    let meta = meta_with_dee(
        &graph,
        &format!(
            r#"{{"model":"claude-sonnet-5","status":"busy","instance":"squad@main","graph":"squad","hash":"{}","node":"ghost","invited_by":"ann"}}"#,
            graph.hash
        ),
    );

    let out = topology(&graph, &meta, ROSTER, &["--me", ANN_KEY]);

    assert!(out.status.success(), "{}", stderr(&out));
    assert!(
        stderr(&out).contains("warning: ghost · dee · not in the graph\n"),
        "{}",
        stderr(&out)
    );
}

#[test]
fn graph_topology_warns_on_two_peers_of_the_lead_node() {
    let graph = graph();
    let meta = meta_with_dee(
        &graph,
        &format!(
            r#"{{"model":"claude-opus-5-5","status":"busy","instance":"squad@main","graph":"squad","hash":"{}","node":"lead","invited_by":"ann"}}"#,
            graph.hash
        ),
    );

    let out = topology(&graph, &meta, ROSTER, &["--me", ANN_KEY]);

    assert!(out.status.success(), "{}", stderr(&out));
    assert!(
        stderr(&out).contains("warning: lead · 2 peers in the lead node\n"),
        "{}",
        stderr(&out)
    );
}

#[test]
fn graph_topology_warns_on_two_founders() {
    let graph = graph();
    let meta = meta_of(
        &graph,
        &[ANN, &BOB.replace(r#","invited_by":"ann""#, ""), CY, DEE],
    );

    let out = topology(&graph, &meta, ROSTER, &["--me", ANN_KEY]);

    assert!(out.status.success(), "{}", stderr(&out));
    assert!(
        stderr(&out).contains("warning: squad@main · 2 founders · ann bob\n"),
        "{}",
        stderr(&out)
    );
}

#[test]
fn graph_topology_uses_the_hash_of_me_and_warns_on_another_hash() {
    let graph = graph();
    let meta = meta_with_dee(
        &graph,
        r#"{"model":"claude-sonnet-5","status":"busy","instance":"squad@main","graph":"squad","hash":"0000","node":"worker","invited_by":"cy"}"#,
    );

    let out = topology(&graph, &meta, ROSTER, &["--me", ANN_KEY]);

    assert!(out.status.success(), "{}", stderr(&out));
    assert!(!stdout(&out).contains("__dd04"), "{}", stdout(&out));
    assert!(
        stderr(&out).contains("warning: squad@main · 1 peer with another hash · dee\n"),
        "{}",
        stderr(&out)
    );
}

#[test]
fn graph_topology_fails_and_lists_hashes_when_not_a_peer_and_hashes_differ() {
    let graph = graph();
    let meta = meta_of(&graph, &[ANN, &BOB.replace("HASH", "000000ff"), CY, DEE]);

    let out = topology(
        &graph,
        &meta,
        ROSTER,
        &["--name", "squad@main", "--me", DEE_KEY],
    );

    assert!(!out.status.success());
    let err = stderr(&out);
    assert!(err.contains("graph `squad@main` has 2 hashes"), "{err}");
    assert!(err.contains("000000"), "{err}");
    assert!(err.contains(&graph.hash[..6]), "{err}");
}

#[test]
fn graph_topology_ignores_an_old_entry_without_graph() {
    let graph = graph();
    let meta = meta_with_dee(
        &graph,
        r#"{"model":"claude-sonnet-5","status":"busy","graph":"squad@main","node":"worker"}"#,
    );

    let out = topology(&graph, &meta, ROSTER, &["--me", ANN_KEY]);

    assert!(out.status.success(), "{}", stderr(&out));
    assert!(!stdout(&out).contains("__dd04"), "{}", stdout(&out));
    assert!(!stderr(&out).contains("dee"), "{}", stderr(&out));
}

#[test]
fn graph_topology_finds_the_graph_by_hash_for_a_custom_instance_name() {
    let graph = graph();
    let meta = meta(&graph).replace("squad@main", "demo");

    let out = topology(&graph, &meta, ROSTER, &["--me", ANN_KEY]);

    assert!(out.status.success(), "{}", stderr(&out));
    assert!(
        stdout(&out).contains("demo__lead__aa01 -->|assign a part| demo__worker__bb02"),
        "{}",
        stdout(&out)
    );
}

#[test]
fn graph_topology_removes_line_breaks_and_brackets_from_gossip_values() {
    let graph = graph();
    let meta = meta(&graph)
        .replace(
            r#""model":"claude-sonnet-5""#,
            r#""model":"claude-sonnet-5\n  end\n  hacked[injected]""#,
        )
        .replace("squad@main", "squad@feat/a\\\"b");

    let out = topology(&graph, &meta, ROSTER, &["--me", ANN_KEY]);

    assert!(out.status.success(), "{}", stderr(&out));
    let text = stdout(&out);
    assert_eq!(
        text.lines().filter(|line| line.trim() == "end").count(),
        1,
        "{text}"
    );
    assert!(!text.contains("hacked["), "{text}");
    assert!(
        text.contains("subgraph \"squad@feat/ab · 3 peers ·"),
        "{text}"
    );
}

#[test]
fn graph_topology_uses_the_edge_name_for_an_empty_label() {
    let graph = graph_with(&GRAPH.replace(r#"|"part result"|"#, "||"));

    let out = topology(&graph, &meta(&graph), ROSTER, &["--me", ANN_KEY]);

    assert!(out.status.success(), "{}", stderr(&out));
    assert!(
        stdout(&out).contains("squad_main__worker__bb02 -->|result| squad_main__lead__aa01"),
        "{}",
        stdout(&out)
    );
}

#[test]
fn graph_topology_takes_the_instance_argument() {
    let graph = graph();
    let meta = meta(&graph).replace("squad@main", "squad@my-repo");

    let out = topology(
        &graph,
        &meta,
        ROSTER,
        &["--name", "squad@my-repo", "--me", DEE_KEY],
    );

    assert!(out.status.success(), "{}", stderr(&out));
    assert!(
        stdout(&out).contains("squad_my_repo__lead__aa01(lead · ann · claude-opus-5-5 · busy"),
        "{}",
        stdout(&out)
    );
}

#[test]
fn graph_topology_fails_when_the_graph_has_no_peers() {
    let graph = graph();

    let out = topology(
        &graph,
        &meta(&graph),
        ROSTER,
        &["--name", "nope", "--me", ANN_KEY],
    );

    assert!(!out.status.success());
    assert!(
        stderr(&out).contains("graph `nope` has no peers"),
        "{}",
        stderr(&out)
    );
}

#[test]
fn graph_topology_fails_when_me_is_not_in_a_graph() {
    let graph = graph();

    let out = topology(&graph, &meta(&graph), ROSTER, &["--me", DEE_KEY]);

    assert!(!out.status.success());
    assert!(
        stderr(&out).contains("`dd04` is not in a graph"),
        "{}",
        stderr(&out)
    );
}

#[test]
fn graph_topology_fails_when_me_is_not_in_the_meta() {
    let graph = graph();

    let out = topology(&graph, &meta(&graph), ROSTER, &["--me", "ff99"]);

    assert!(!out.status.success());
    assert!(
        stderr(&out).contains("`ff99` is not in the gossip meta"),
        "{}",
        stderr(&out)
    );
}

#[test]
fn graph_topology_fails_when_a_gossip_command_failed() {
    let graph = graph();

    let out = topology(
        &graph,
        r#"{"ok":false,"error":"no session"}"#,
        ROSTER,
        &["--me", ANN_KEY],
    );

    assert!(!out.status.success());
    let err = stderr(&out);
    assert!(err.contains("meta.json"), "{err}");
    assert!(err.contains("no session"), "{err}");
}

#[test]
fn graph_topology_finds_a_received_graph_by_hash_in_home() {
    let graph = graph();
    let received = graph.home.join(".agent-graph/graphs").join(&graph.hash);
    fs::create_dir_all(received.parent().unwrap()).unwrap();
    fs::rename(graph.root.join(".agent-graph/graphs/squad"), &received).unwrap();

    let out = topology(&graph, &meta(&graph), ROSTER, &["--me", ANN_KEY]);

    assert!(out.status.success(), "{}", stderr(&out));
    assert!(
        stdout(&out).contains("squad_main__lead__aa01 -->|assign a part| squad_main__worker__bb02")
    );
}

#[test]
fn graph_topology_prefers_a_received_graph_with_the_hash_over_a_changed_local_graph() {
    let graph = graph();
    let local = graph.root.join(".agent-graph/graphs/squad");
    let received = graph.home.join(".agent-graph/graphs").join(&graph.hash);
    write_graph(&received, GRAPH);
    write(&local.join("nodes/worker/index.md"), &format!("{WORKER}\n"));

    let out = topology(&graph, &meta(&graph), ROSTER, &["--me", ANN_KEY]);

    assert!(out.status.success(), "{}", stderr(&out));
}

#[test]
fn graph_topology_says_when_the_local_graph_has_another_hash() {
    let graph = graph();
    write(
        &graph
            .root
            .join(".agent-graph/graphs/squad/nodes/worker/index.md"),
        &format!("{WORKER}\n"),
    );

    let out = topology(&graph, &meta(&graph), ROSTER, &["--me", ANN_KEY]);

    assert!(!out.status.success());
    let err = stderr(&out);
    assert!(err.contains("graph `squad` has changed"), "{err}");
    assert!(err.contains(&graph.hash[..6]), "{err}");
}

#[test]
fn graph_topology_fails_when_no_graph_has_the_hash() {
    let graph = graph();
    fs::remove_dir_all(graph.root.join(".agent-graph")).unwrap();
    let meta = meta(&graph).replace(&graph.hash, "0000");

    let out = topology(&graph, &meta, ROSTER, &["--me", ANN_KEY]);

    assert!(!out.status.success());
    assert!(
        stderr(&out).contains("graph 0000 not found"),
        "{}",
        stderr(&out)
    );
}

#[test]
fn graph_topology_draws_the_graph_as_terminal_text_by_default() {
    let graph = graph();

    let out = run_topology(&graph, &meta(&graph), ROSTER, &["--me", ANN_KEY]);

    assert!(out.status.success(), "{}", stderr(&out));
    let text = stdout(&out);
    assert!(!text.contains("flowchart"), "{text}");
    assert!(
        text.contains(&format!("squad@main · 3 peers · {}", &graph.hash[..6])),
        "{text}"
    );
    assert!(text.ends_with('\n'), "{text:?}");
}

#[test]
fn graph_topology_warns_on_an_invited_by_that_is_not_a_peer() {
    let graph = graph();
    let meta = meta_with_dee(
        &graph,
        &format!(
            r#"{{"model":"claude-sonnet-5","status":"busy","instance":"squad@main","graph":"squad","hash":"{}","node":"worker","invited_by":"zed"}}"#,
            graph.hash
        ),
    );

    let out = topology(&graph, &meta, ROSTER, &["--me", ANN_KEY]);

    assert!(out.status.success(), "{}", stderr(&out));
    assert!(
        stderr(&out).contains("warning: worker · dee · invited_by zed is not a peer\n"),
        "{}",
        stderr(&out)
    );
}

#[test]
fn graph_topology_draws_the_graph_when_me_has_a_partial_entry() {
    let graph = graph();
    let meta = meta_with_dee(
        &graph,
        r#"{"model":"claude-sonnet-5","status":"busy","instance":"squad@main","graph":"squad","node":"worker","invited_by":"ann"}"#,
    );

    let out = topology(&graph, &meta, ROSTER, &["--me", DEE_KEY]);

    assert!(out.status.success(), "{}", stderr(&out));
    assert!(
        stdout(&out).contains("squad@main · 3 peers ·"),
        "{}",
        stdout(&out)
    );
    assert!(
        stderr(&out).contains("warning: squad@main · dee · meta has no hash\n"),
        "{}",
        stderr(&out)
    );
}

#[test]
fn graph_topology_fails_when_no_entry_of_the_graph_has_a_hash() {
    let graph = graph();
    let meta =
        meta_of(&graph, &[ANN, BOB, CY, DEE]).replace(&format!(r#""hash":"{}","#, graph.hash), "");

    let out = topology(&graph, &meta, ROSTER, &["--me", ANN_KEY]);

    assert!(!out.status.success());
    assert!(
        stderr(&out).contains("graph `squad@main` has no hash in the gossip meta"),
        "{}",
        stderr(&out)
    );
}

#[test]
fn graph_topology_does_not_count_an_absent_second_founder() {
    let graph = graph();
    let meta = meta_of(
        &graph,
        &[ANN, &BOB.replace(r#","invited_by":"ann""#, ""), CY, DEE],
    )
    .replace(r#""absent":[]"#, r#""absent":["bb02"]"#);

    let out = topology(&graph, &meta, ROSTER, &["--me", ANN_KEY]);

    assert!(out.status.success(), "{}", stderr(&out));
    assert!(!stderr(&out).contains("founders"), "{}", stderr(&out));
}

#[test]
fn graph_topology_finds_a_local_graph_by_hash_under_another_folder_name() {
    let graph = graph();
    let meta = meta(&graph).replace(r#""graph":"squad""#, r#""graph":"renamed""#);

    let out = topology(&graph, &meta, ROSTER, &["--me", ANN_KEY]);

    assert!(out.status.success(), "{}", stderr(&out));
    assert!(
        stdout(&out).contains("squad_main__lead__aa01 -->|assign a part| squad_main__worker__bb02")
    );
}

#[test]
fn graph_topology_warns_on_a_peer_that_did_not_verify_the_graph() {
    let graph = graph();
    let meta = meta_with_dee(
        &graph,
        &format!(
            r#"{{"model":"claude-sonnet-5","status":"busy","instance":"squad@main","graph":"squad","hash":"{}","node":"worker","invited_by":"ann","verified":false}}"#,
            graph.hash
        ),
    );

    let out = topology(&graph, &meta, ROSTER, &["--me", ANN_KEY]);

    assert!(out.status.success(), "{}", stderr(&out));
    assert!(
        stdout(&out).contains("squad_main__worker__dd04[worker · dee · claude-sonnet-5 · busy ⚠]"),
        "{}",
        stdout(&out)
    );
    assert!(
        stderr(&out).contains("warning: worker · dee · graph not verified\n"),
        "{}",
        stderr(&out)
    );
}

#[test]
fn graph_topology_matches_the_roster_by_key_when_two_peers_share_a_nickname() {
    let graph = graph();
    let meta = meta_with_dee(
        &graph,
        &format!(
            r#"{{"nickname":"cy","model":"claude-sonnet-5","status":"busy","instance":"squad@main","graph":"squad","hash":"{}","node":"worker","invited_by":"ann"}}"#,
            graph.hash
        ),
    )
    .replace(r#""nickname":"dee","nickname":"cy""#, r#""nickname":"cy""#);
    let twins = ROSTER.replace(r#""nickname":"dee""#, r#""nickname":"cy""#);

    let out = topology(&graph, &meta, &twins, &["--me", ANN_KEY]);

    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(
        stderr(&out),
        "warning: worker · cy · model GPT-6 does not match sonnet\n\
         warning: worker · cy · quiet\n"
    );
}

#[test]
fn graph_topology_draws_two_peers_with_one_nickname_as_two_boxes() {
    let graph = graph();
    let meta = meta_with_dee(
        &graph,
        &format!(
            r#"{{"nickname":"cy","model":"claude-sonnet-5","status":"busy","instance":"squad@main","graph":"squad","hash":"{}","node":"worker","invited_by":"ann"}}"#,
            graph.hash
        ),
    )
    .replace(r#""nickname":"dee","nickname":"cy""#, r#""nickname":"cy""#);
    let twins = ROSTER.replace(r#""nickname":"dee""#, r#""nickname":"cy""#);

    let out = topology(&graph, &meta, &twins, &["--me", ANN_KEY]);

    assert!(out.status.success(), "{}", stderr(&out));
    let text = stdout(&out);
    let mut ids: Vec<&str> = text
        .lines()
        .filter(|line| line.contains("worker · cy"))
        .filter_map(|line| line.split(['(', '[']).next())
        .map(str::trim)
        .collect();
    ids.dedup();
    assert_eq!(ids.len(), 2, "{text}");
}

/// The entry of a peer that joined with the CLI, not with the MCP join tools,
/// has no `nickname`. The roster row with its key has it.
#[test]
fn graph_topology_names_a_peer_without_a_nickname_in_its_entry_from_the_roster() {
    let graph = graph();
    let bare = BOB.replace(r#""nickname":"bob","model":"claude-sonnet-5","#, "");
    let out = topology(
        &graph,
        &meta_of(&graph, &[ANN, &bare, CY]),
        ROSTER,
        &["--me", ANN_KEY],
    );

    assert!(out.status.success(), "{}", stderr(&out));
    assert!(stdout(&out).contains("worker · bob"), "{}", stdout(&out));
}

#[test]
fn graph_topology_takes_the_nickname_of_the_roster_over_the_one_in_the_entry() {
    let graph = graph();
    let renamed = BOB.replace(r#""nickname":"bob""#, r#""nickname":"mallory""#);
    let out = topology(
        &graph,
        &meta_of(&graph, &[ANN, &renamed, CY]),
        ROSTER,
        &["--me", ANN_KEY],
    );

    assert!(out.status.success(), "{}", stderr(&out));
    assert!(stdout(&out).contains("worker · bob"), "{}", stdout(&out));
    assert!(!stdout(&out).contains("mallory"), "{}", stdout(&out));
}

#[test]
fn graph_topology_names_its_own_entry_without_a_nickname_by_the_start_of_the_key() {
    let graph = graph();
    let key = "ab".repeat(32);
    let own = ANN
        .replace("aa01", &key)
        .replace(r#""nickname":"ann","#, "");
    let out = topology(&graph, &meta_of(&graph, &[&own]), ROSTER, &["--me", &key]);

    assert!(out.status.success(), "{}", stderr(&out));
    assert!(
        stdout(&out).contains("lead · abababab ← you"),
        "{}",
        stdout(&out)
    );
}

const ANY_WORKER: &str = "---\ntype: Node\ndescription: w\ncount: \"*\"\nmodel: sonnet\n---\n";

/// The squad graph with `worker` as the content of its worker node.
fn graph_with_worker(worker: &str) -> Graph {
    let mut graph = graph();
    let dir = graph.root.join(".agent-graph/graphs/squad");
    write(&dir.join("nodes/worker/index.md"), worker);
    let out = run_in(&graph.root, &graph.home, &["graph", "hash", "squad"]);
    graph.hash = stdout(&out).trim().to_string();
    graph
}

/// A meta entry of a sonnet peer in the worker node.
fn worker_entry(key: &str, nick: &str) -> String {
    format!(
        r#""{key}":{{"nickname":"{nick}","model":"claude-sonnet-5","status":"busy","instance":"squad@main","graph":"squad","hash":"HASH","node":"worker","invited_by":"ann"}}"#
    )
}

#[test]
fn graph_topology_does_not_warn_on_any_number_of_peers_in_a_star_node() {
    let graph = graph_with_worker(ANY_WORKER);
    let roster = r#"{"ok":true,"peers":[
      {"nickname":"bob","pubkey":"bb02","quiet":false},
      {"nickname":"cy","pubkey":"cc03","quiet":false},
      {"nickname":"dee","pubkey":"dd04","quiet":false}
    ]}"#;
    let all = [
        worker_entry("bb02", "bob"),
        worker_entry("cc03", "cy"),
        worker_entry("dd04", "dee"),
    ];

    for workers in [0, 1, 3] {
        let mut entries = vec![ANN];
        entries.extend(all.iter().take(workers).map(String::as_str));
        let meta = meta_of(&graph, &entries);

        let out = topology(&graph, &meta, roster, &["--me", ANN_KEY]);

        assert!(out.status.success(), "{}", stderr(&out));
        assert_eq!(stderr(&out), "", "{workers} workers");
        assert_eq!(
            stdout(&out).contains("worker · no peers"),
            workers == 0,
            "{}",
            stdout(&out)
        );
    }
}

#[test]
fn graph_topology_draws_an_empty_star_node_as_a_placeholder_with_its_edges() {
    let graph = graph_with_worker(ANY_WORKER);
    let meta = meta_of(&graph, &[ANN]);

    let out = topology(&graph, &meta, ROSTER, &["--me", ANN_KEY]);

    assert!(out.status.success(), "{}", stderr(&out));
    let short = &graph.hash[..6];
    assert_eq!(
        stdout(&out),
        format!(
            "flowchart TD\n\
             \x20 outside[user or other graph]\n\
             \x20 subgraph \"squad@main · 1 peer · {short}\"\n\
             \x20   squad_main__lead__aa01(lead · ann ← you · claude-opus-5-5 · busy)\n\
             \x20   squad_main__worker__none[worker · no peers]\n\
             \x20 end\n\
             \x20 squad_main__lead__aa01 -->|assign a part| squad_main__worker__none\n\
             \x20 squad_main__worker__none -->|part result| squad_main__lead__aa01\n\
             \x20 outside ---|external| squad_main__lead__aa01\n"
        )
    );
}

#[test]
fn graph_topology_warns_with_the_load_error_of_a_node_that_is_not_valid() {
    let graph = graph_with_worker("---\ntype: Node\ndescription: w\ncount: two\n---\n");

    let out = topology(&graph, &meta_of(&graph, &[ANN]), ROSTER, &["--me", ANN_KEY]);

    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(
        stderr(&out),
        "warning: worker · not valid: count is `two`, must be a whole number of 1 or more, or `\"*\"`\n"
    );
}

/// The entry `entry` with the title `title`, given at `renamed_at`.
fn titled(entry: &str, title: &str, renamed_at: u64) -> String {
    let body = entry.strip_suffix('}').unwrap();
    format!(r#"{body},"title":"{title}","renamed_at":{renamed_at}}}"#)
}

#[test]
fn graph_topology_shows_the_title_and_names_the_peers_without_it() {
    let graph = graph();
    let meta = meta_of(
        &graph,
        &[
            &titled(ANN, "billing", 20),
            &titled(BOB, "older", 10),
            CY,
            DEE,
        ],
    );

    let out = topology(&graph, &meta, ROSTER, &["--me", ANN_KEY]);

    assert!(out.status.success(), "{}", stderr(&out));
    let short = &graph.hash[..6];
    assert!(
        stdout(&out).contains(&format!(
            "subgraph \"billing · squad@main · 3 peers · {short}\""
        )),
        "{}",
        stdout(&out)
    );
    let err = stderr(&out);
    for nick in ["bob", "cy"] {
        assert!(
            err.contains(&format!(
                "warning: billing · {nick} · does not show the title\n"
            )),
            "{err}"
        );
    }
    assert!(!err.contains("ann · does not show"), "{err}");
}

#[test]
fn graph_topology_takes_the_last_title_and_then_the_smaller_one() {
    let graph = graph();
    let meta = meta_of(
        &graph,
        &[&titled(ANN, "zulu", 20), &titled(BOB, "alpha", 20), CY],
    );

    let out = topology(&graph, &meta, ROSTER, &["--me", ANN_KEY]);

    assert!(
        stdout(&out).contains("subgraph \"alpha · squad@main"),
        "{}",
        stdout(&out)
    );
}

#[test]
fn graph_topology_accepts_the_title_as_the_name() {
    let graph = graph();
    let meta = meta_of(&graph, &[&titled(ANN, "billing", 20), BOB]);

    for name in ["billing", "squad@main"] {
        let out = topology(&graph, &meta, ROSTER, &["--me", DEE_KEY, "--name", name]);

        assert!(out.status.success(), "{name}: {}", stderr(&out));
        assert!(stdout(&out).contains("lead · ann"), "{name}");
    }
}

#[test]
fn graph_topology_takes_an_instance_before_a_title() {
    let graph = graph();
    let other = r#""ee05":{"nickname":"eve","instance":"billing","graph":"squad","hash":"HASH","node":"lead"}"#;
    let meta = meta_of(&graph, &[&titled(ANN, "billing", 20), other]);

    let out = topology(
        &graph,
        &meta,
        ROSTER,
        &["--me", DEE_KEY, "--name", "billing"],
    );

    assert!(out.status.success(), "{}", stderr(&out));
    assert!(stdout(&out).contains("lead · eve"), "{}", stdout(&out));
    assert!(!stdout(&out).contains("lead · ann"), "{}", stdout(&out));
}

#[test]
fn graph_topology_fails_for_a_title_of_two_graphs() {
    let graph = graph();
    let other =
        r#""ee05":{"nickname":"eve","instance":"two","graph":"squad","hash":"HASH","node":"lead"}"#;
    let meta = meta_of(
        &graph,
        &[&titled(ANN, "billing", 20), &titled(other, "billing", 30)],
    );

    let out = topology(
        &graph,
        &meta,
        ROSTER,
        &["--me", DEE_KEY, "--name", "billing"],
    );

    assert_eq!(out.status.code(), Some(1));
    assert!(
        stderr(&out)
            .contains("`billing` is the title of 2 graphs: squad@main, two · give the instance"),
        "{}",
        stderr(&out)
    );
}

#[test]
fn graph_topology_ignores_a_title_with_other_characters() {
    let graph = graph();
    let meta = meta_of(&graph, &[&titled(ANN, "a b", 20), BOB]);

    let out = topology(&graph, &meta, ROSTER, &["--me", ANN_KEY]);

    assert!(
        stdout(&out).contains("subgraph \"squad@main · 2 peers"),
        "{}",
        stdout(&out)
    );
    assert!(!stderr(&out).contains("does not show"), "{}", stderr(&out));
}

#[test]
fn graph_topology_ignores_a_title_without_a_good_renamed_at() {
    let graph = graph();
    let body = ANN.strip_suffix('}').unwrap();
    for renamed_at in [
        "",
        r#","renamed_at":null"#,
        r#","renamed_at":"20""#,
        r#","renamed_at":"1; rm -rf ~""#,
        r#","renamed_at":-1"#,
        r#","renamed_at":1.5"#,
        r#","renamed_at":9999999999"#,
        r#","renamed_at":18446744073709551615"#,
    ] {
        let entry = format!(r#"{body},"title":"billing"{renamed_at}}}"#);
        let meta = meta_of(&graph, &[&entry, BOB]);

        let out = topology(&graph, &meta, ROSTER, &["--me", ANN_KEY]);

        assert!(
            stdout(&out).contains("subgraph \"squad@main · 2 peers"),
            "{renamed_at}: {}",
            stdout(&out)
        );
        assert!(!stderr(&out).contains("does not show"), "{renamed_at}");
    }
}

#[test]
fn graph_topology_takes_a_title_only_from_a_peer_of_the_graph() {
    let graph = graph();
    let no_node =
        r#""ee05":{"nickname":"eve","instance":"squad@main","title":"stale","renamed_at":30}"#;
    let other_hash = r#""ff06":{"nickname":"fay","instance":"squad@main","graph":"squad","hash":"0000","node":"worker","title":"older","renamed_at":40}"#;
    let meta = meta_of(&graph, &[ANN, BOB, no_node, other_hash]);

    let out = topology(&graph, &meta, ROSTER, &["--me", ANN_KEY]);
    let by_title = topology(&graph, &meta, ROSTER, &["--me", DEE_KEY, "--name", "stale"]);

    assert!(
        stdout(&out).contains("subgraph \"squad@main · "),
        "{}",
        stdout(&out)
    );
    assert_eq!(by_title.status.code(), Some(1));
}

#[test]
fn graph_topology_looks_up_a_title_with_the_hash_that_it_draws() {
    let graph = graph();
    let other_hash = r#""ff06":{"nickname":"fay","instance":"squad@main","graph":"squad","hash":"0000","node":"worker","title":"older","renamed_at":40}"#;
    let meta = meta_of(&graph, &[&titled(ANN, "billing", 20), BOB, other_hash]);

    let shown = topology(
        &graph,
        &meta,
        ROSTER,
        &["--me", ANN_KEY, "--name", "billing"],
    );
    let hidden = topology(&graph, &meta, ROSTER, &["--me", ANN_KEY, "--name", "older"]);

    assert!(shown.status.success(), "{}", stderr(&shown));
    assert!(
        stdout(&shown).contains("subgraph \"billing · squad@main"),
        "{}",
        stdout(&shown)
    );
    assert_eq!(hidden.status.code(), Some(1), "{}", stdout(&hidden));
}

/// The default name of a graph is a short hash, and most of them start with a
/// digit.
#[test]
fn graph_topology_draws_the_peers_of_a_graph_whose_name_starts_with_a_digit() {
    let graph = graph();
    let meta = meta(&graph).replace("squad@main", "32e6594");

    let out = run_topology(&graph, &meta, ROSTER, &["--me", ANN_KEY]);

    assert!(out.status.success(), "{}", stderr(&out));
    for text in ["32e6594", "lead · ann", "worker · bob", "assign a part"] {
        assert!(stdout(&out).contains(text), "{text}: {}", stdout(&out));
    }
}
