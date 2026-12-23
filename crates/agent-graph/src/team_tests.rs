use std::fs;
use std::sync::Mutex;

use serde_json::Map;
use tempfile::TempDir;

use super::*;

const GRAPH: &str = r#"---
type: Graph
description: d
scope: branch
---

GRAPH TEXT

```mermaid
flowchart LR
  subgraph squad
    lead(("lead")):::lead
    worker(("worker"))
    lead assign@-->|"assign a part"| worker
  end
```

## Edges

### assign

Give a part.
"#;

#[derive(Debug)]
struct FakeTask {
    id: String,
    from: String,
    to: String,
    label: String,
    text: String,
    state: String,
    review: bool,
    notes: Vec<String>,
}

#[derive(Debug, Default)]
struct Shared {
    /// (pid, nickname) of each member. Its session key is `key-<nickname>`,
    /// and `key-<nickname>-<pid>` for a second member with a nickname: a
    /// command of that nickname acts for the first one.
    members: Vec<(u32, String)>,
    /// The session keys of the peers that died.
    absent: Vec<String>,
    /// The session keys of the absent peers that the roster still lists.
    lingering: Vec<String>,
    /// The roster cannot be read after a peer returns a result.
    roster_fails_after_a_result: bool,
    /// How many reads of the state see nothing yet: a slow arrival.
    slow_state_reads: usize,
    /// The gossip refuses to cancel a task.
    refuses_cancel: bool,
    /// How many times a meta entry was patched.
    meta_merges: usize,
    /// The nicknames of the peers that went quiet.
    quiet: Vec<String>,
    meta: Map<String, Value>,
    state: Map<String, Value>,
    tasks: Vec<FakeTask>,
    broadcasts: Vec<String>,
}

impl Shared {
    /// The rows of `agent-gossip session` for the agent process `pid`.
    fn sessions_of(&self, pid: u32) -> Vec<Value> {
        let mine = self.members.iter().enumerate();
        let mine = mine.filter(|(_, (owner, _))| *owner == pid);
        mine.map(|(at, (_, nickname))| {
            let tasks: Vec<Value> = self
                .tasks
                .iter()
                .filter(|task| task.from == *nickname || task.to == *nickname)
                .map(|task| {
                    let sent = task.from == *nickname;
                    json!({
                        "id": task.id, "label": task.label, "state": task.state,
                        "review": task.review,
                        "direction": if sent { "sent" } else { "received" },
                        "peer": if sent { &task.to } else { &task.from },
                    })
                })
                .collect();
            let key = member_key(&self.members, at);
            json!({"gossip": "g", "nickname": nickname, "pubkey": key, "tasks": tasks})
        })
        .collect()
    }

    /// The `absent` of `agent-gossip meta get`: the peers that died, and the
    /// quiet ones that have an entry.
    fn absent_of_meta(&self) -> Vec<String> {
        let quiet = (0..self.members.len())
            .filter(|&at| self.quiet.contains(&self.members[at].1))
            .map(|at| member_key(&self.members, at))
            .filter(|key| self.meta.contains_key(key));
        self.absent.iter().cloned().chain(quiet).collect()
    }

    /// The rows of `agent-gossip peers` for the session `own`: the live others.
    fn peers_of(&self, own: &str) -> Vec<Value> {
        (0..self.members.len())
            .map(|at| (member_key(&self.members, at), &self.members[at].1))
            .filter(|(key, nickname)| {
                *nickname != own && (!self.absent.contains(key) || self.lingering.contains(key))
            })
            .map(|(key, nickname)| {
                let quiet = self.quiet.contains(nickname);
                json!({"nickname": nickname, "pubkey": key, "quiet": quiet})
            })
            .collect()
    }
}

/// An `agent-gossip` with every peer of one gossip in memory.
#[derive(Debug, Default)]
struct FakeGossip(Mutex<Shared>);

fn key(nickname: &str) -> String {
    format!("key-{nickname}")
}

fn member_key(members: &[(u32, String)], at: usize) -> String {
    let (pid, nickname) = &members[at];
    if members[..at].iter().any(|(_, name)| name == nickname) {
        format!("{}-{pid}", key(nickname))
    } else {
        key(nickname)
    }
}

/// What `agent-gossip` keeps of a task label: at most 120 characters, without
/// control characters.
fn cut_label(label: &str) -> String {
    let visible: String = label.chars().filter(|char| !char.is_control()).collect();
    let capped: String = visible.trim().chars().take(120).collect();
    capped.trim_end().to_string()
}

fn patch(document: &mut Map<String, Value>, key: String, patch: &str) {
    let patch: Map<String, Value> = serde_json::from_str(patch).unwrap();
    let entry = document.entry(key).or_insert_with(|| json!({}));
    for (field, value) in patch {
        if value.is_null() {
            entry.as_object_mut().unwrap().remove(&field);
        } else {
            entry[field] = value;
        }
    }
}

impl Run for FakeGossip {
    fn run(&self, args: &[&str]) -> Result<String> {
        let mut room = self.0.lock().unwrap();
        let flag = |name: &str| {
            let at = args.iter().position(|arg| *arg == name)?;
            args.get(at + 1).copied()
        };
        let own = flag("--nickname").unwrap_or_default().to_string();
        let text = flag("--text").unwrap_or_default().to_string();
        let task_id = flag("--task-id");
        let out = match (args[0], args[1]) {
            ("session", _) => {
                let pid: u32 = flag("--session-pid").unwrap().parse()?;
                json!({"ok": true, "sessions": room.sessions_of(pid)})
            }
            ("peers", _) => {
                let handed_in = room.tasks.iter().any(|task| task.review);
                if room.roster_fails_after_a_result && handed_in {
                    bail!("agent-gossip peers: the daemon is busy");
                }
                json!({"ok": true, "peers": room.peers_of(&own)})
            }
            ("meta", "get") => {
                json!({"ok": true, "document": room.meta, "absent": room.absent_of_meta()})
            }
            ("state", "get") if room.slow_state_reads > 0 => {
                room.slow_state_reads -= 1;
                json!({"ok": true, "document": {}})
            }
            ("state", "get") => json!({"ok": true, "document": room.state}),
            ("meta", "merge") => {
                room.meta_merges += 1;
                patch(&mut room.meta, key(&own), flag("--merge").unwrap());
                json!({"ok": true})
            }
            ("state", "merge") => {
                patch(&mut room.state, key(&own), flag("--merge").unwrap());
                json!({"ok": true})
            }
            ("a2a", "broadcast") => {
                room.broadcasts.push(text);
                json!({"ok": true})
            }
            ("a2a", "call") if task_id.is_none() => {
                let id = format!("task-{}", room.tasks.len());
                room.tasks.push(FakeTask {
                    id,
                    from: own,
                    to: flag("--to").unwrap().to_string(),
                    label: cut_label(flag("--label").unwrap()),
                    text,
                    state: "submitted".to_string(),
                    review: false,
                    notes: Vec::new(),
                });
                json!({"result": {}})
            }
            ("a2a", _) if room.refuses_cancel && args.contains(&"CancelTask") => {
                bail!("agent-gossip a2a call: unknown peer");
            }
            ("a2a", verb) => {
                let task = room
                    .tasks
                    .iter_mut()
                    .find(|task| Some(task.id.as_str()) == task_id)
                    .unwrap();
                task.notes.push(text);
                task.review = verb == "artifact";
                task.state = match verb {
                    "artifact" => "input-required",
                    "status" => flag("--state").unwrap(),
                    _ if args.contains(&"--approve") => "completed",
                    _ if args.contains(&"CancelTask") => "canceled",
                    _ => "working",
                }
                .to_string();
                json!({"result": {}})
            }
            other => panic!("unknown command {other:?}"),
        };
        Ok(out.to_string())
    }
}

/// A gossip, a project with the graph `squad` (1 lead, 2 workers), and a home
/// folder per peer, as if each peer were on its own machine.
struct Lab {
    tmp: TempDir,
    gossip: FakeGossip,
}

impl Lab {
    /// The first peer has the project. The pids are above the ones that macOS
    /// and Linux give, so no statusline of a real agent changes.
    fn new(base: u32, nicknames: &[&str]) -> Self {
        let tmp = TempDir::new().unwrap();
        let graph = tmp.path().join("project/.agent-graph/graphs/squad");
        for (file, text) in [
            ("index.md", GRAPH),
            (
                "nodes/lead/index.md",
                "---\ntype: Node\ndescription: l\n---\nLEAD TEXT\n",
            ),
            (
                "nodes/worker/index.md",
                "---\ntype: Node\ndescription: w\ncount: 2\nmodel: sonnet\n---\nWORKER TEXT\n",
            ),
        ] {
            let path = graph.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        let lab = Self {
            tmp,
            gossip: FakeGossip::default(),
        };
        for (pid, nickname) in (base..).zip(nicknames) {
            lab.gossip
                .0
                .lock()
                .unwrap()
                .members
                .push((pid, (*nickname).to_string()));
        }
        lab
    }

    fn env(&self, nickname: &str) -> Env<'_> {
        let shared = self.gossip.0.lock().unwrap();
        let (pid, _) = shared
            .members
            .iter()
            .find(|(_, name)| name == nickname)
            .unwrap();
        let home = self.tmp.path().join("home").join(nickname);
        let project = self.tmp.path().join("project");
        fs::create_dir_all(&home).unwrap();
        Env {
            cwd: if *nickname == shared.members[0].1 {
                project
            } else {
                home.clone()
            },
            home,
            pid: *pid,
            run: &self.gossip,
            pause: Duration::ZERO,
        }
    }

    /// The offers that no peer answered, as (task id, peer).
    fn offers(&self) -> Vec<(String, String)> {
        let shared = self.gossip.0.lock().unwrap();
        shared
            .tasks
            .iter()
            .filter(|task| task.state == "submitted")
            .map(|task| (task.id.clone(), task.to.clone()))
            .collect()
    }

    fn entry(&self, nickname: &str) -> Value {
        self.gossip
            .0
            .lock()
            .unwrap()
            .meta
            .get(&key(nickname))
            .cloned()
            .unwrap_or_default()
    }

    fn set_meta(&self, nickname: &str, text: &str) {
        patch(&mut self.gossip.0.lock().unwrap().meta, key(nickname), text);
    }

    fn task_state(&self, id: &str) -> String {
        let shared = self.gossip.0.lock().unwrap();
        shared
            .tasks
            .iter()
            .find(|task| task.id == id)
            .unwrap()
            .state
            .clone()
    }
}

impl Lab {
    fn dies(&self, nickname: &str) {
        self.gossip.0.lock().unwrap().absent.push(key(nickname));
    }

    fn goes_quiet(&self, nickname: &str) {
        self.gossip
            .0
            .lock()
            .unwrap()
            .quiet
            .push(nickname.to_string());
    }
}

impl Lab {
    /// A call of `from` that opens a task to `to`, past the checks of the graph
    /// tools. Returns the task id.
    fn call(&self, from: &str, to: &str, label: &str) -> String {
        let args = [
            "a2a",
            "call",
            "--nickname",
            from,
            "--to",
            to,
            "--label",
            label,
            "--text",
            "x",
        ];
        self.gossip.run(&args).unwrap();
        format!("task-{}", self.gossip.0.lock().unwrap().tasks.len() - 1)
    }

    /// The graph `s1` of ann, with bob in it as a worker.
    fn with_worker(base: u32) -> Self {
        let lab = Self::new(base, &["ann", "bob", "dan"]);
        up(&lab.env("ann"), "squad", None, Some("s1")).unwrap();
        let (id, _) = lab.offers().remove(0);
        join(&lab.env("bob"), &id).unwrap();
        advance(&lab.env("ann")).unwrap();
        lab.set_meta("bob", r#"{"joined_at": 1}"#);
        lab
    }
}

impl Drop for Lab {
    fn drop(&mut self) {
        for (pid, _) in &self.gossip.0.lock().unwrap().members {
            let _ = state::remove(*pid);
        }
    }
}

#[test]
fn a_graph_fills_over_the_gossip_and_goes_down() {
    let lab = Lab::new(4_100_000_000, &["ann", "bob", "cid"]);

    let report = up(&lab.env("ann"), "squad", None, Some("s1")).unwrap();
    assert!(
        report.contains("GRAPH TEXT") && report.contains("LEAD TEXT"),
        "{report}"
    );
    assert!(!report.contains("WORKER TEXT"), "{report}");
    let ann = lab.entry("ann");
    assert_eq!(
        (&ann["instance"], &ann["node"]),
        (&json!("s1"), &json!("lead"))
    );
    assert_eq!(ann["leader"], true);
    assert_eq!(ann["invited_by"], Value::Null, "the founder has no inviter");
    let offers = lab.offers();
    assert_eq!(offers.len(), 2);

    for (id, peer) in &offers {
        // The home of the peer has no graph: the files come through the state.
        let text = join(&lab.env(peer), id).unwrap();
        assert!(
            text.contains("GRAPH TEXT") && text.contains("WORKER TEXT"),
            "{text}"
        );
        let entry = lab.entry(peer);
        assert_eq!(entry["hash"], ann["hash"]);
        assert_eq!(entry["invited_by"], "ann");
        assert_eq!(entry["verified"], Value::Null, "the peer checked the hash");
        assert_eq!(entry["leader"], Value::Null);
    }

    let settled = advance(&lab.env("ann")).unwrap();
    assert!(settled.contains("No offer is open."), "{settled}");
    assert!(
        offers
            .iter()
            .all(|(id, _)| lab.task_state(id) == "completed")
    );
    {
        let shared = lab.gossip.0.lock().unwrap();
        assert_eq!(
            shared.broadcasts,
            ["graph s1 is up: lead ann, worker bob cid"]
        );
        assert_eq!(shared.state[&key("ann")], json!({}), "the files are gone");
    }
    let drawing = draw(&lab.env("bob"), None, false).unwrap();
    assert!(
        drawing.contains("cid") && !drawing.contains("warning:"),
        "{drawing}"
    );

    down(&lab.env("ann"), None).unwrap();
    assert_eq!(lab.entry("ann")["instance"], Value::Null);
    let told = lab
        .gossip
        .0
        .lock()
        .unwrap()
        .broadcasts
        .last()
        .unwrap()
        .clone();
    assert!(told.starts_with("graph s1 is down."), "{told}");
    leave(&lab.env("bob"), Some("other")).unwrap();
    assert_eq!(
        lab.entry("bob")["instance"],
        "s1",
        "another graph went down"
    );
    leave(&lab.env("bob"), Some("s1")).unwrap();
    assert_eq!(lab.entry("bob")["instance"], Value::Null);
}

#[test]
fn a_node_goes_first_to_a_peer_with_its_model_and_once_to_each_peer() {
    let lab = Lab::new(4_100_000_100, &["ann", "bob", "cid", "dan"]);
    lab.set_meta("dan", r#"{"model": "Claude Sonnet 5.6"}"#);

    up(&lab.env("ann"), "squad", None, Some("s1")).unwrap();
    let offers = lab.offers();
    let peers: Vec<&str> = offers.iter().map(|(_, peer)| peer.as_str()).collect();
    assert_eq!(peers, ["dan", "bob"]);

    // A peer that already has a graph declines, and the place goes to the next.
    lab.set_meta("bob", r#"{"instance": "other", "node": "x"}"#);
    let error = join(&lab.env("bob"), &offers[1].0).unwrap_err();
    assert!(error.to_string().contains("in graph other"), "{error}");
    assert_eq!(lab.task_state(&offers[1].0), "failed");
    assert_eq!(lab.entry("bob")["instance"], "other", "its place stays");
    lab.set_meta("bob", r#"{"instance": null, "node": null}"#);

    let report = advance(&lab.env("ann")).unwrap();
    assert!(report.contains("offered: worker to cid"), "{report}");
    let again = advance(&lab.env("ann")).unwrap();
    assert!(
        !again.contains("offered"),
        "nothing is offered twice: {again}"
    );
    let count = lab.gossip.0.lock().unwrap().tasks.len();
    assert_eq!(count, 3);
}

#[test]
fn an_offer_with_no_right_meta_entry_is_not_approved() {
    let lab = Lab::new(4_100_000_200, &["ann", "bob"]);
    up(&lab.env("ann"), "squad", None, Some("s1")).unwrap();
    let (id, _) = lab.offers().remove(0);
    lab.gossip
        .run(&[
            "a2a",
            "artifact",
            "--nickname",
            "bob",
            "--task-id",
            &id,
            "--text",
            "loaded worker",
        ])
        .unwrap();

    let report = advance(&lab.env("ann")).unwrap();

    assert!(report.contains("asked again: bob"), "{report}");
    assert_eq!(lab.task_state(&id), "working");
}

#[test]
fn a_peer_with_only_gossip_tools_can_follow_the_brief() {
    let lab = Lab::new(4_100_000_300, &["ann", "bob"]);
    up(&lab.env("ann"), "squad", None, Some("s1")).unwrap();
    let (id, _) = lab.offers().remove(0);
    let (text, state) = {
        let shared = lab.gossip.0.lock().unwrap();
        (
            shared.tasks[0].text.clone(),
            Value::Object(shared.state.clone()),
        )
    };
    let quoted: Vec<&str> = text.split('"').collect();
    let at = quoted
        .iter()
        .position(|part| part.ends_with("document["))
        .unwrap();
    let (slice, hash) = (quoted[at + 1], quoted[at + 3]);
    let files = &state[slice]["graph_files"][hash];
    assert!(files["index.md"].as_str().unwrap().contains("GRAPH TEXT"));
    assert!(
        files["nodes/worker/index.md"]
            .as_str()
            .unwrap()
            .contains("WORKER TEXT")
    );

    let entry = text
        .split("apply_meta_merge: ")
        .nth(1)
        .unwrap()
        .lines()
        .next()
        .unwrap();
    lab.set_meta("bob", entry);
    lab.gossip
        .run(&[
            "a2a",
            "artifact",
            "--nickname",
            "bob",
            "--task-id",
            &id,
            "--text",
            "loaded worker",
        ])
        .unwrap();
    let report = advance(&lab.env("ann")).unwrap();
    assert!(report.contains("joined: bob as worker"), "{report}");
    assert_eq!(lab.entry("bob")["verified"], false);
}

#[test]
fn a_join_that_fails_declines_the_offer() {
    let lab = Lab::new(4_100_000_400, &["ann", "bob"]);
    up(&lab.env("ann"), "squad", None, Some("s1")).unwrap();
    let (id, _) = lab.offers().remove(0);
    let hash = lab.entry("ann")["hash"].as_str().unwrap().to_string();
    let forged = json!({ "graph_files": { hash: { "index.md": "forged" } } });
    lab.gossip
        .run(&[
            "state",
            "merge",
            "--nickname",
            "ann",
            "--merge",
            &forged.to_string(),
        ])
        .unwrap();

    let error = format!("{:#}", join(&lab.env("bob"), &id).unwrap_err());

    assert!(error.contains("do not have the hash"), "{error}");
    assert_eq!(lab.task_state(&id), "failed");
    assert_eq!(lab.entry("bob")["instance"], Value::Null);
}

#[test]
fn the_smaller_nickname_keeps_a_graph_that_two_peers_start() {
    let lab = Lab::new(4_100_000_500, &["zed", "bob"]);
    up(&lab.env("zed"), "squad", None, Some("s1")).unwrap();
    let hash = lab.entry("zed")["hash"].clone();
    let rival = json!({"instance": "s1", "graph": "squad", "hash": hash, "node": "lead"});
    lab.set_meta("bob", &rival.to_string());

    let report = advance(&lab.env("zed")).unwrap();

    assert!(report.contains("bob keeps it"), "{report}");
    assert_eq!(lab.entry("zed")["instance"], Value::Null);
    assert_eq!(lab.task_state("task-0"), "canceled");
}

#[test]
fn any_peer_can_invite_over_the_count_but_not_a_second_lead() {
    let lab = Lab::new(4_100_000_600, &["ann", "bob", "cid", "dan"]);
    up(&lab.env("ann"), "squad", None, Some("s1")).unwrap();
    for (id, peer) in lab.offers() {
        join(&lab.env(&peer), &id).unwrap();
    }
    advance(&lab.env("ann")).unwrap();

    assert!(invite(&lab.env("bob"), "lead", None).is_err());
    assert!(
        invite(&lab.env("bob"), "nope", None)
            .unwrap_err()
            .to_string()
            .contains("lead, worker")
    );
    assert!(
        invite(&lab.env("bob"), "worker", Some("cid")).is_err(),
        "cid has a node"
    );
    invite(&lab.env("bob"), "worker", Some("dan")).unwrap();
    let (id, _) = lab.offers().remove(0);
    join(&lab.env("dan"), &id).unwrap();
    let report = advance(&lab.env("bob")).unwrap();
    assert!(report.contains("joined: dan as worker"), "{report}");
    assert_eq!(lab.entry("dan")["invited_by"], "bob");
}

#[test]
fn a_graph_does_not_start_twice_or_with_a_bad_name() {
    let lab = Lab::new(4_100_000_700, &["ann", "bob"]);
    let bad = up(&lab.env("ann"), "squad", None, Some("a b")).unwrap_err();
    assert!(bad.to_string().contains("bad name"), "{bad}");
    assert_eq!(lab.entry("ann"), Value::Null);
    up(&lab.env("ann"), "squad", None, Some("s1")).unwrap();
    let again = up(&lab.env("ann"), "squad", None, Some("s2")).unwrap_err();
    assert!(again.to_string().contains("graph_leave first"), "{again}");
}

#[test]
fn a_peer_that_joins_the_gossip_after_the_start_gets_no_offer() {
    let lab = Lab::new(4_100_000_800, &["ann", "bob"]);
    let report = up(&lab.env("ann"), "squad", None, Some("s1")).unwrap();
    assert!(
        report.contains("short: worker needs 1 more of 2"),
        "{report}"
    );
    lab.gossip
        .0
        .lock()
        .unwrap()
        .members
        .push((4_100_000_803, "late".to_string()));

    // The place that bob declines stays open too.
    let (id, _) = lab.offers().remove(0);
    lab.set_meta("bob", r#"{"instance": "other", "node": "x"}"#);
    join(&lab.env("bob"), &id).unwrap_err();
    let settled = advance(&lab.env("ann")).unwrap();
    assert!(
        settled.contains("short: worker needs 2 more of 2"),
        "{settled}"
    );
    assert!(settled.contains("No offer is open."), "{settled}");
    assert_eq!(lab.offers(), []);
    let slice = lab.gossip.0.lock().unwrap().state[&key("ann")].clone();
    assert_eq!(slice, json!({}), "nothing stays in the state");

    invite(&lab.env("ann"), "worker", Some("late")).unwrap();
    assert_eq!(lab.offers().len(), 1, "an invite still works");
}

#[test]
fn a_star_node_gets_peers_only_by_an_invite() {
    let lab = Lab::new(4_100_000_900, &["ann", "bob", "cid"]);
    let worker = lab
        .tmp
        .path()
        .join("project/.agent-graph/graphs/squad/nodes/worker/index.md");
    let text = "---\ntype: Node\ndescription: w\ncount: \"*\"\n---\nWORKER TEXT\n";
    fs::write(worker, text).unwrap();

    let report = up(&lab.env("ann"), "squad", None, Some("s1")).unwrap();
    assert!(lab.offers().is_empty(), "{report}");
    assert!(report.contains("any number: worker"), "{report}");
    assert!(!report.contains("short:"), "{report}");

    for _ in 0..2 {
        invite(&lab.env("ann"), "worker", None).unwrap();
    }
    for (id, peer) in lab.offers() {
        join(&lab.env(&peer), &id).unwrap();
    }
    let settled = advance(&lab.env("ann")).unwrap();
    assert!(
        settled.contains("joined: bob") && settled.contains("joined: cid"),
        "{settled}"
    );
    let drawing = draw(&lab.env("ann"), None, false).unwrap();
    assert!(!drawing.contains("warning:"), "{drawing}");
}

#[test]
fn a_rename_reaches_each_peer_and_the_ones_that_join_later() {
    let lab = Lab::new(4_100_001_000, &["ann", "bob", "cid"]);
    up(&lab.env("ann"), "squad", None, Some("s1")).unwrap();
    let offers = lab.offers();
    join(&lab.env("bob"), &offers[0].0).unwrap();
    let shown = |nickname: &str| {
        let file = format!("/tmp/agent-graph/{}.json", lab.env(nickname).pid);
        let state: Value = serde_json::from_str(&fs::read_to_string(file).unwrap()).unwrap();
        state["name"].clone()
    };

    let report = rename(&lab.env("ann"), "billing").unwrap();
    assert!(report.contains("told: bob."), "{report}");
    assert_eq!(shown("bob"), "s1");
    let synced = advance(&lab.env("bob")).unwrap();
    assert!(synced.contains("shown as: billing"), "{synced}");
    // This peer took its offer after the rename.
    join(&lab.env("cid"), &offers[1].0).unwrap();
    for nickname in ["ann", "bob", "cid"] {
        assert_eq!(shown(nickname), "billing", "{nickname}");
        assert_eq!(lab.entry(nickname)["title"], "billing");
        assert_eq!(lab.entry(nickname)["instance"], "s1");
    }
    let drawing = draw(&lab.env("ann"), Some("billing"), false).unwrap();
    assert!(!drawing.contains("warning:"), "{drawing}");

    // Two renames in one second: the later one still wins.
    rename(&lab.env("bob"), "payments").unwrap();
    advance(&lab.env("ann")).unwrap();
    assert_eq!(shown("ann"), "payments");

    down(&lab.env("ann"), Some("payments")).unwrap();
    assert_eq!(
        lab.entry("ann"),
        json!({"nickname": "ann", "status": "idle"})
    );
    leave(&lab.env("bob"), Some("s1")).unwrap();
    assert_eq!(lab.entry("bob")["title"], Value::Null);
}

#[test]
fn a_rename_needs_a_good_and_free_name() {
    let lab = Lab::new(4_100_001_100, &["ann", "bob"]);
    assert!(rename(&lab.env("ann"), "x").is_err(), "ann is in no graph");
    up(&lab.env("ann"), "squad", None, Some("s1")).unwrap();
    lab.set_meta(
        "bob",
        r#"{"instance": "other", "node": "x", "title": "taken"}"#,
    );

    for (name, reason) in [
        ("-x", "bad name"),
        ("a'b", "bad name"),
        ("other", "another graph"),
        ("taken", "another graph"),
    ] {
        let error = rename(&lab.env("ann"), name).unwrap_err().to_string();
        assert!(error.contains(reason), "{name}: {error}");
    }
    let same = rename(&lab.env("ann"), "s1").unwrap();
    assert!(same.contains("already"), "{same}");
    assert_eq!(lab.entry("ann")["title"], Value::Null);
}

#[test]
fn a_peer_that_died_frees_its_place() {
    let lab = Lab::new(4_100_001_200, &["ann", "bob", "cid", "dan"]);
    up(&lab.env("ann"), "squad", None, Some("s1")).unwrap();
    let offers = lab.offers();
    join(&lab.env("bob"), &offers[0].0).unwrap();
    assert!(invite(&lab.env("bob"), "lead", None).is_err());

    // Bob's offer is approved, so only bob's entry says that bob holds a place.
    advance(&lab.env("ann")).unwrap();
    lab.dies("bob");
    let report = advance(&lab.env("ann")).unwrap();
    assert!(report.contains("offered: worker to dan"), "{report}");

    join(&lab.env("cid"), &offers[1].0).unwrap();
    assert!(invite(&lab.env("cid"), "lead", None).is_err());
    lab.dies("ann");
    let drawing = draw(&lab.env("cid"), None, false).unwrap();
    assert!(
        !drawing.contains("lead · ann") && !drawing.contains("worker · bob"),
        "{drawing}"
    );
    invite(&lab.env("cid"), "lead", None).unwrap();
}

#[test]
fn a_quiet_peer_gets_no_offer() {
    let lab = Lab::new(4_100_001_300, &["ann", "bob", "cid"]);
    lab.goes_quiet("bob");

    up(&lab.env("ann"), "squad", None, Some("s1")).unwrap();

    let peers: Vec<String> = lab.offers().into_iter().map(|(_, peer)| peer).collect();
    assert_eq!(peers, ["cid"]);
    let error = invite(&lab.env("ann"), "worker", Some("bob")).unwrap_err();
    assert!(error.to_string().contains("not free"), "{error}");
}

#[test]
fn a_nickname_of_two_peers_gets_no_offer_and_no_invite() {
    let lab = Lab::new(4_100_001_400, &["ann", "bob", "cid", "bob"]);

    up(&lab.env("ann"), "squad", None, Some("s1")).unwrap();

    let peers: Vec<String> = lab.offers().into_iter().map(|(_, peer)| peer).collect();
    assert_eq!(peers, ["cid"]);
    let error = invite(&lab.env("ann"), "worker", Some("bob")).unwrap_err();
    assert!(error.to_string().contains("not unique"), "{error}");
    // Only the two of them are free: cid has the offer.
    let none = invite(&lab.env("ann"), "worker", None).unwrap_err();
    assert!(none.to_string().contains("no peer"), "{none}");
}

#[test]
fn an_offer_of_a_peer_outside_the_graph_takes_no_place_away() {
    let lab = Lab::with_worker(4_100_001_500);
    let before = lab.entry("bob");
    let forged = lab.call("dan", "bob", "graph · s1 · worker");

    let error = format!("{:#}", join(&lab.env("bob"), &forged).unwrap_err());

    assert!(error.contains("dan is not in graph s1"), "{error}");
    assert_eq!(lab.task_state(&forged), "failed");
    assert_eq!(lab.entry("bob"), before);
}

#[test]
fn an_offer_of_the_node_that_this_peer_holds_does_not_take_it_again() {
    let lab = Lab::with_worker(4_100_001_600);
    let before = lab.entry("bob");
    let again = lab.call("ann", "bob", "graph · s1 · worker");

    let text = join(&lab.env("bob"), &again).unwrap();

    assert!(text.contains("WORKER TEXT"), "{text}");
    assert_eq!(lab.entry("bob"), before, "joined_at stays");
    assert_eq!(lab.task_state(&again), "input-required", "handed in");
}

#[test]
fn a_bare_entry_with_the_instance_is_no_rival_founder() {
    let lab = Lab::new(4_100_001_700, &["zed", "bob", "cid"]);
    up(&lab.env("zed"), "squad", None, Some("s1")).unwrap();
    let hash = lab.entry("zed")["hash"].as_str().unwrap().to_string();
    // No node, and another hash.
    lab.set_meta("bob", r#"{"instance": "s1"}"#);
    lab.set_meta("cid", r#"{"instance": "s1", "node": "lead", "hash": "0"}"#);
    let report = advance(&lab.env("zed")).unwrap();
    assert!(!report.contains("keeps it"), "{report}");
    // The hash, and still no node.
    lab.set_meta("bob", &json!({ "hash": hash }).to_string());
    let still = advance(&lab.env("zed")).unwrap();
    assert!(!still.contains("keeps it"), "{still}");
    assert_eq!(lab.entry("zed")["instance"], "s1");
}

#[test]
fn an_offer_with_a_bad_name_is_declined_before_anything_is_written() {
    for (base, instance, graph, node) in [
        (4_100_001_800, "a b", "squad", "worker"),
        (4_100_001_900, "s1", "sq uad", "worker"),
        (4_100_002_000, "s1", "squad", "wor ker"),
    ] {
        let lab = Lab::new(base, &["ann", "bob"]);
        up(&lab.env("ann"), "squad", None, Some("s1")).unwrap();
        let patch = json!({ "instance": instance, "graph": graph });
        lab.set_meta("ann", &patch.to_string());
        let id = lab.call("ann", "bob", &label(instance, node));

        let error = format!("{:#}", join(&lab.env("bob"), &id).unwrap_err());

        assert!(error.contains("bad name"), "{error}");
        assert_eq!(lab.task_state(&id), "failed");
        assert_eq!(lab.entry("bob"), Value::Null);
        assert!(!lab.env("bob").home.join(".agent-graph").exists());
    }
}

#[test]
fn a_graph_does_not_start_with_a_name_too_long_for_a_label() {
    let lab = Lab::new(4_100_002_100, &["ann", "bob", "cid"]);
    // `graph · <instance> · worker` is 17 characters and the instance.
    let long = "a".repeat(104);

    let error = up(&lab.env("ann"), "squad", None, Some(&long)).unwrap_err();

    assert!(error.to_string().contains("120"), "{error}");
    assert_eq!(lab.entry("ann"), Value::Null);
    assert_eq!(lab.offers(), []);

    up(&lab.env("ann"), "squad", None, Some(&long[1..])).unwrap();
    for (id, peer) in lab.offers() {
        join(&lab.env(&peer), &id).unwrap();
    }
}

#[test]
fn a_graph_has_one_lead_while_its_offer_is_open() {
    let lab = Lab::new(4_100_002_200, &["ann", "bob", "cid", "dan"]);
    up(&lab.env("ann"), "squad", Some("worker"), Some("s1")).unwrap();
    let offers = lab.offers();
    assert_eq!(offers[0].1, "bob", "the lead goes to bob");

    let error = invite(&lab.env("ann"), "lead", Some("dan")).unwrap_err();
    assert!(error.to_string().contains("offer"), "{error}");

    // Another session cannot see the offer of ann.
    join(&lab.env("cid"), &offers[1].0).unwrap();
    invite(&lab.env("cid"), "lead", Some("dan")).unwrap();
    let second = lab.offers().pop().unwrap().0;
    join(&lab.env("bob"), &offers[0].0).unwrap();

    let declined = format!("{:#}", join(&lab.env("dan"), &second).unwrap_err());

    assert!(declined.contains("lead"), "{declined}");
    assert_eq!(lab.task_state(&second), "failed");
    assert_eq!(lab.entry("dan")["instance"], Value::Null);
}

/// Nothing of a graph that did not start: no meta entry, no statusline file,
/// and nothing in the state.
fn assert_nothing_started(lab: &Lab) {
    let file = format!("/tmp/agent-graph/{}.json", lab.env("ann").pid);
    assert!(!Path::new(&file).is_file(), "{file}");
    assert_eq!(lab.entry("ann")["instance"], Value::Null);
    let slice = lab.gossip.0.lock().unwrap().state.get(&key("ann")).cloned();
    assert!(slice.is_none_or(|slice| slice == json!({})));
}

#[test]
fn a_graph_that_cannot_be_packed_leaves_nothing_behind() {
    let lab = Lab::new(4_100_002_300, &["ann", "bob"]);
    let large = lab
        .tmp
        .path()
        .join("project/.agent-graph/graphs/squad/large.md");
    fs::write(large, "x".repeat(600 * 1024)).unwrap();

    let error = up(&lab.env("ann"), "squad", None, Some("s1")).unwrap_err();

    assert!(error.to_string().contains("more than"), "{error}");
    assert_eq!(lab.entry("ann"), Value::Null);
    assert_nothing_started(&lab);
}

#[test]
fn a_graph_whose_first_place_cannot_be_taken_leaves_nothing_behind() {
    let lab = Lab::new(4_100_002_400, &["ann", "bob"]);
    // A folder where the statusline file goes makes its write fail.
    let file = format!("/tmp/agent-graph/{}.json", lab.env("ann").pid);
    fs::create_dir_all(&file).unwrap();

    let result = up(&lab.env("ann"), "squad", None, Some("s1"));

    fs::remove_dir(&file).unwrap();
    let _ = fs::remove_file(format!("{file}.tmp"));
    assert!(result.is_err());
    assert_nothing_started(&lab);
}

#[test]
fn an_offer_to_a_peer_that_is_gone_is_canceled_and_the_place_offered_again() {
    for (base, lingers) in [(4_100_002_500, false), (4_100_002_600, true)] {
        let lab = Lab::new(base, &["ann", "bob", "cid", "dan"]);
        up(&lab.env("ann"), "squad", None, Some("s1")).unwrap();
        let offers = lab.offers();
        assert_eq!(offers[0].1, "bob");
        lab.dies("bob");
        if lingers {
            let mut shared = lab.gossip.0.lock().unwrap();
            shared.lingering.push(key("bob"));
        }

        let report = advance(&lab.env("ann")).unwrap();

        assert!(report.contains("canceled: worker to bob"), "{report}");
        assert!(report.contains("offered: worker to dan"), "{report}");
        assert_eq!(lab.task_state(&offers[0].0), "canceled");
    }
}

#[test]
fn an_offer_to_a_quiet_peer_is_canceled() {
    // A quiet peer is in `absent` only when it has a meta entry.
    for (base, entry) in [(4_100_002_700, None), (4_100_003_000, Some("m"))] {
        let lab = Lab::new(base, &["ann", "bob", "cid", "dan"]);
        up(&lab.env("ann"), "squad", None, Some("s1")).unwrap();
        let offers = lab.offers();
        assert_eq!(offers[0].1, "bob");
        if let Some(model) = entry {
            lab.set_meta("bob", &json!({ "model": model }).to_string());
        }
        lab.goes_quiet("bob");

        let report = advance(&lab.env("ann")).unwrap();

        assert!(
            report.contains("canceled: worker to bob, it does not answer"),
            "{report}"
        );
        assert!(report.contains("offered: worker to dan"), "{report}");
        assert_eq!(lab.task_state(&offers[0].0), "canceled");
    }
}

#[test]
fn a_roster_that_cannot_be_read_after_the_result_does_not_take_the_place() {
    let lab = Lab::new(4_100_002_800, &["ann", "bob"]);
    up(&lab.env("ann"), "squad", None, Some("s1")).unwrap();
    let (id, _) = lab.offers().remove(0);
    lab.gossip.0.lock().unwrap().roster_fails_after_a_result = true;

    let text = join(&lab.env("bob"), &id).unwrap();

    assert!(text.contains("WORKER TEXT"), "{text}");
    assert!(!text.contains("is up:"), "{text}");
    assert_eq!(lab.entry("bob")["node"], "worker");
    assert_eq!(lab.task_state(&id), "input-required");
}

#[test]
fn a_join_waits_15_reads_for_the_files_of_the_graph() {
    let lab = Lab::new(4_100_002_900, &["ann", "bob"]);
    up(&lab.env("ann"), "squad", None, Some("s1")).unwrap();
    let (id, _) = lab.offers().remove(0);
    lab.gossip.0.lock().unwrap().slow_state_reads = 14;

    join(&lab.env("bob"), &id).unwrap();
}

#[test]
fn a_founder_that_loses_before_any_offer_leaves_nothing_in_the_state() {
    let lab = Lab::new(4_100_003_100, &["zed", "bob"]);
    up(&lab.env("zed"), "squad", None, Some("s1")).unwrap();
    let hash = lab.entry("zed")["hash"].clone();
    // As when the rival shows up between the write of the state and the offers.
    lab.gossip.0.lock().unwrap().tasks.clear();
    let left = json!({"graph_files": {"h": {}}, "graph_candidates": []});
    patch(
        &mut lab.gossip.0.lock().unwrap().state,
        key("zed"),
        &left.to_string(),
    );
    let rival = json!({"instance": "s1", "graph": "squad", "hash": hash, "node": "lead"});
    lab.set_meta("bob", &rival.to_string());

    let report = advance(&lab.env("zed")).unwrap();

    assert!(report.contains("bob keeps it"), "{report}");
    let slice = lab.gossip.0.lock().unwrap().state[&key("zed")].clone();
    assert_eq!(slice, json!({}));
}

#[test]
fn a_cancel_that_the_gossip_refuses_does_not_stop_the_graph() {
    let lab = Lab::new(4_100_003_200, &["ann", "bob", "cid", "dan"]);
    up(&lab.env("ann"), "squad", None, Some("s1")).unwrap();
    let offers = lab.offers();
    lab.dies("bob");
    lab.gossip.0.lock().unwrap().refuses_cancel = true;

    let report = advance(&lab.env("ann")).unwrap();

    assert!(report.contains("cannot cancel worker to bob"), "{report}");
    assert!(report.contains("offered: worker to dan"), "{report}");
    assert!(!report.contains("bob for worker"), "{report}");
    assert_eq!(lab.task_state(&offers[0].0), "submitted");
}

#[test]
fn a_second_join_of_a_result_that_waits_sends_nothing() {
    let lab = Lab::new(4_100_003_300, &["ann", "bob"]);
    up(&lab.env("ann"), "squad", None, Some("s1")).unwrap();
    let (id, _) = lab.offers().remove(0);
    join(&lab.env("bob"), &id).unwrap();
    let sent = || lab.gossip.0.lock().unwrap().tasks[0].notes.len();
    let before = sent();

    let text = join(&lab.env("bob"), &id).unwrap();

    assert!(text.contains("WORKER TEXT"), "{text}");
    assert_eq!(sent(), before);
}

/// `role` is the one text that `agent-gossip` shows in its header as it is.
#[test]
fn the_role_of_a_peer_names_its_node_and_the_shown_name_of_its_graph() {
    let lab = Lab::new(4_100_003_400, &["ann", "bob", "cid"]);
    let role = |nickname: &str| lab.entry(nickname)["role"].clone();
    let merges = || lab.gossip.0.lock().unwrap().meta_merges;
    up(&lab.env("ann"), "squad", None, Some("s1")).unwrap();
    assert_eq!(role("ann"), "lead in graph s1");
    let offers = lab.offers();
    join(&lab.env("bob"), &offers[0].0).unwrap();
    assert_eq!(role("bob"), "worker in graph s1");

    rename(&lab.env("ann"), "billing").unwrap();
    assert_eq!(role("ann"), "lead in graph billing");
    advance(&lab.env("bob")).unwrap();
    assert_eq!(role("bob"), "worker in graph billing");
    let before = merges();
    advance(&lab.env("bob")).unwrap();
    rename(&lab.env("ann"), "billing").unwrap();
    assert_eq!(merges(), before, "nothing changed");

    // This peer takes its offer after the rename.
    join(&lab.env("cid"), &offers[1].0).unwrap();
    assert_eq!(role("cid"), "worker in graph billing");
    rename(&lab.env("bob"), "payments").unwrap();
    assert_eq!(role("bob"), "worker in graph payments");
    advance(&lab.env("ann")).unwrap();
    assert_eq!(role("ann"), "lead in graph payments");

    leave(&lab.env("cid"), None).unwrap();
    assert_eq!(role("cid"), Value::Null);
    down(&lab.env("ann"), None).unwrap();
    assert_eq!(role("ann"), Value::Null);
}

#[test]
fn a_peer_with_only_gossip_tools_gets_its_role_from_the_steps() {
    let lab = Lab::new(4_100_003_500, &["ann", "bob", "cid", "dan"]);
    up(&lab.env("ann"), "squad", None, Some("s1")).unwrap();
    let offers = lab.offers();
    let brief = |at: usize| lab.gossip.0.lock().unwrap().tasks[at].text.clone();
    assert!(
        brief(0).contains(r#""role":"worker in graph s1""#),
        "{}",
        brief(0)
    );
    join(&lab.env("bob"), &offers[0].0).unwrap();
    let last = || {
        lab.gossip
            .0
            .lock()
            .unwrap()
            .broadcasts
            .last()
            .unwrap()
            .clone()
    };

    rename(&lab.env("ann"), "billing").unwrap();
    assert!(
        last().contains(r#""role":"<your node> in graph billing""#),
        "{}",
        last()
    );
    invite(&lab.env("ann"), "worker", Some("dan")).unwrap();
    let opened = lab.gossip.0.lock().unwrap().tasks.len();
    let invited = brief(opened - 1);
    assert!(
        invited.contains(r#""role":"worker in graph billing""#),
        "{invited}"
    );
    down(&lab.env("ann"), None).unwrap();
    assert!(last().contains(r#""role":null"#), "{}", last());
}
