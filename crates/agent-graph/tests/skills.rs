//! Run commands from the rendered skills in `bash`, with a stub
//! `agent-gossip` that records its arguments.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;
use tempfile::TempDir;

fn rendered_skill(dir: &Path, skill: &str) -> String {
    let dest = dir.join("skills");
    let out = Command::new(env!("CARGO_BIN_EXE_agent-graph"))
        .args(["plug", "--path", dest.to_str().unwrap()])
        .env("HOME", dir)
        .output()
        .unwrap();
    assert!(out.status.success());
    fs::read_to_string(dest.join(skill).join("SKILL.md")).unwrap()
}

/// The first `bash` block after `heading` that contains `marker`.
fn bash_block(text: &str, heading: &str, marker: &str) -> String {
    let section = &text[text.find(heading).unwrap()..];
    section
        .split("```bash\n")
        .skip(1)
        .map(|block| &block[..block.find("```").unwrap()])
        .find(|block| block.contains(marker))
        .unwrap()
        .to_string()
}

/// A folder with an `agent-gossip` that writes each argument on its own line
/// (NUL-separated) to `args`.
fn stub(dir: &Path) -> PathBuf {
    let bin = dir.join("bin");
    fs::create_dir_all(&bin).unwrap();
    let script = bin.join("agent-gossip");
    fs::write(
        &script,
        format!(
            "#!/bin/sh\nfor arg in \"$@\"; do printf '%s\\0' \"$arg\"; done > {}\n",
            dir.join("args").display()
        ),
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    }
    bin
}

#[test]
fn node_offer_brief_runs_in_bash_and_gives_the_invitee_valid_meta_json() {
    let tmp = TempDir::new().unwrap();
    let dir = tmp.path();
    let skill = rendered_skill(dir, "graph-node-invite");
    let command = bash_block(&skill, "## Node offer", "a2a call")
        .replace("<id>", "worker")
        .replace("<node>", "worker");
    let bin = stub(dir);

    let out = Command::new("bash")
        .args(["-c", &command])
        .env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
        .env("GOSSIP", "g1")
        .env("INVITER", "ann")
        .env("PEER", "bob")
        .env("INSTANCE", "demo")
        .env("GRAPH", "squad1")
        .env("HASH", "abc123")
        .env("CONTEXT_HASH", "c0ffee")
        .env("TITLE", "billing")
        .env("RENAMED_AT", "1700000001")
        .output()
        .unwrap();

    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let args = fs::read_to_string(dir.join("args")).unwrap();
    let args: Vec<&str> = args.trim_end_matches('\0').split('\0').collect();
    let text = args[args.iter().position(|arg| *arg == "--text").unwrap() + 1];
    assert!(args.contains(&"bob"), "{args:?}");
    let merge = text
        .split("--merge '")
        .nth(1)
        .and_then(|rest| rest.split('\'').next())
        .unwrap_or_else(|| panic!("no merge in the brief: {text}"))
        .replace("<leader>", "")
        .replace("<epoch seconds>", "1700000000");
    let json: Value =
        serde_json::from_str(&merge).unwrap_or_else(|error| panic!("{error}: {merge}"));
    assert!(
        json.get("peers").is_none(),
        "the merge is the own slice: {merge}"
    );
    let entry = &json;
    assert_eq!(entry["instance"], "demo");
    assert_eq!(entry["graph"], "squad1");
    assert_eq!(entry["hash"], "abc123");
    assert_eq!(entry["node"], "worker");
    assert_eq!(entry["invited_by"], "ann");
    assert_eq!(entry["joined_at"], 1_700_000_000);
    assert_clears_title(entry);
    assert!(text.contains("--to 'ann' "), "{text}");
    assert!(!text.contains("--to ann "), "an unquoted nickname: {text}");
    assert!(
        text.contains("\"$NICKNAME\""),
        "the invitee's own nickname stays a variable: {text}"
    );
    assert!(text.contains("Context hash: c0ffee."), "{text}");
    assert!(
        text.contains("Title: billing. Renamed at: 1700000001."),
        "{text}"
    );
    assert!(
        text.contains(r#"{\"title\":\"billing\",\"renamed_at\":1700000001}"#)
            || text.contains(r#"{"title":"billing","renamed_at":1700000001}"#),
        "{text}"
    );
    assert!(
        text.contains("graph demo is now shown as"),
        "the brief lets the invitee follow a rename: {text}"
    );
    assert!(text.contains("send node abc123/worker"), "{text}");
    let unverified = text
        .split("--merge '")
        .skip(1)
        .filter_map(|rest| rest.split('\'').next())
        .find(|candidate| candidate.contains("verified"))
        .unwrap_or_else(|| panic!("no merge with verified in the brief: {text}"))
        .replace("<leader>", "")
        .replace("<epoch seconds>", "1700000000");
    let unverified_json: Value =
        serde_json::from_str(&unverified).unwrap_or_else(|error| panic!("{error}: {unverified}"));
    let unverified_entry = &unverified_json;
    assert_eq!(unverified_entry["verified"], false);
    assert_clears_title(unverified_entry);
    assert_eq!(unverified_entry["instance"], "demo");
    assert_eq!(unverified_entry["node"], "worker");
    assert_eq!(unverified_entry["joined_at"], 1_700_000_000);
}

/// Run a bash block in `cwd` with the real `agent-graph` and a stub
/// `agent-gossip` on `PATH`, and return its stdout.
fn run_block(block: &str, cwd: &Path, bin: &Path, env: &[(&str, &str)]) -> String {
    let agent_graph = Path::new(env!("CARGO_BIN_EXE_agent-graph"));
    let out = Command::new("bash")
        .args(["-c", block])
        .current_dir(cwd)
        .env(
            "PATH",
            format!(
                "{}:{}:/usr/bin:/bin",
                bin.display(),
                agent_graph.parent().unwrap().display()
            ),
        )
        .envs(env.iter().copied())
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn send_node_gives_the_node_context_that_matches_the_context_hash_of_the_offer() {
    let tmp = TempDir::new().unwrap();
    let dir = tmp.path();
    let project = dir.join("project");
    fs::create_dir_all(&project).unwrap();
    let init = Command::new(env!("CARGO_BIN_EXE_agent-graph"))
        .args(["graph", "init"])
        .current_dir(&project)
        .output()
        .unwrap();
    assert!(init.status.success());
    let skill = rendered_skill(dir, "graph-node-invite");
    let bin = stub(dir);
    let hash = format!("skills-test-{}", std::process::id());
    let env = [
        ("GOSSIP", "g1"),
        ("NICKNAME", "ann"),
        ("SOURCE", "squad1"),
        ("HASH", hash.as_str()),
    ];

    let hash_block = bash_block(&skill, "## Node offer", "CONTEXT_HASH=")
        .replace("<node>", "worker")
        + "\necho \"$CONTEXT_HASH\"\n";
    let context_hash = run_block(&hash_block, &project, &bin, &env);
    let send_block = bash_block(&skill, "## Drive", "graph node-up")
        .replace("<node>", "worker")
        .replace("<task id>", "t1");
    run_block(&send_block, &project, &bin, &env);

    let sent = PathBuf::from(format!("/tmp/{hash}-worker.md"));
    let body = fs::read(&sent).unwrap();
    let digest = Command::new("shasum")
        .args(["-a", "256"])
        .arg(&sent)
        .output()
        .unwrap()
        .stdout;
    fs::remove_file(&sent).unwrap();
    let expected = Command::new(env!("CARGO_BIN_EXE_agent-graph"))
        .args(["graph", "node-up", "squad1/worker"])
        .current_dir(&project)
        .output()
        .unwrap()
        .stdout;
    assert_eq!(body, expected);
    let digest = String::from_utf8(digest).unwrap();
    assert_eq!(
        context_hash.trim(),
        digest.split_whitespace().next().unwrap()
    );
    let args = fs::read_to_string(dir.join("args")).unwrap();
    assert!(args.contains("artifact"), "{args}");
    assert!(args.contains(&sent.display().to_string()), "{args}");
}

#[test]
fn the_lead_peer_marks_its_meta_entry_with_leader_true() {
    let tmp = TempDir::new().unwrap();
    let graph_up = rendered_skill(tmp.path(), "graph-up");
    let invite = rendered_skill(tmp.path(), "graph-node-invite");

    assert!(graph_up.contains("\"leader\":true"), "graph-up");
    assert!(invite.contains("Lead: <yes|no>"), "the offer brief");
    assert!(invite.contains(r#"\"leader\":true"#), "the offer brief");
}

#[test]
fn every_meta_clear_of_a_graph_entry_also_clears_leader() {
    let tmp = TempDir::new().unwrap();
    for skill in ["graph-up", "graph-leave", "graph-down"] {
        let text = rendered_skill(tmp.path(), skill).replace('\\', "");
        let clears = text.matches(r#""instance":null"#).count();

        assert!(clears > 0, "{skill} has no meta clear");
        assert_eq!(
            text.matches(r#""leader":null"#).count(),
            clears,
            "{skill}: a clear leaves leader:true behind"
        );
        // Join merges write the title fields as null too, so look at each
        // clear on its own.
        for clear in text.split(r#""instance":null"#).skip(1) {
            let clear = &clear[..clear.find('}').unwrap()];
            for field in ["title", "renamed_at"] {
                assert!(
                    clear.contains(&format!(r#""{field}":null"#)),
                    "{skill}: a clear leaves {field} behind: {clear}"
                );
            }
        }
    }
}

#[test]
fn the_offer_brief_puts_leader_in_the_merge_json_for_a_lead_offer() {
    let tmp = TempDir::new().unwrap();
    let skill = rendered_skill(tmp.path(), "graph-node-invite");
    let brief = bash_block(&skill, "## Node offer", "a2a call");

    assert!(brief.contains("<leader>"), "no leader slot in the merge");
    assert!(
        brief.contains(r#"replace <leader> with \"leader\":true, if Lead is yes"#),
        "the brief does not say how to fill the slot"
    );
}

#[test]
fn no_graph_skill_writes_or_reads_the_peers_shape_of_the_meta() {
    let tmp = TempDir::new().unwrap();
    for skill in [
        "graph-up",
        "graph-leave",
        "graph-down",
        "graph-node-invite",
        "graph-topology",
    ] {
        let text = rendered_skill(tmp.path(), skill).replace('\\', "");

        for old in [r#"{"peers":"#, "document.peers", "/peers/"] {
            assert!(!text.contains(old), "{skill} still has `{old}`");
        }
    }
}

#[test]
fn the_graph_skills_find_their_own_entry_by_the_session_key() {
    let tmp = TempDir::new().unwrap();
    let topology = rendered_skill(tmp.path(), "graph-topology");

    assert!(topology.contains(r#"--me "$PUBKEY""#), "{topology}");
    for skill in ["graph-up", "graph-leave", "graph-down", "graph-node-invite"] {
        let text = rendered_skill(tmp.path(), skill);

        assert!(text.contains("document[$PUBKEY]"), "{skill}");
    }
}

#[test]
fn the_graph_meta_reference_reads_the_nickname_from_the_entry() {
    let tmp = TempDir::new().unwrap();
    for skill in ["graph-up", "graph-down", "graph-node-invite"] {
        let text = rendered_skill(tmp.path(), skill);

        assert!(text.contains("`.nickname`"), "{skill}");
        assert!(
            text.contains("Never join an entry to a roster row"),
            "{skill}"
        );
    }
}

#[test]
fn the_graph_skills_stop_without_a_session_key_and_break_a_nickname_tie_by_key() {
    let tmp = TempDir::new().unwrap();
    let up = rendered_skill(tmp.path(), "graph-up").replace('\n', " ");

    assert!(up.contains("If it has no `pubkey`"), "no stop");
    assert!(up.contains("nicknames are equal, the smaller key"), "tie");
}

#[test]
fn the_graph_meta_reference_says_a_restart_gives_a_new_key() {
    let tmp = TempDir::new().unwrap();
    let text = rendered_skill(tmp.path(), "graph-down");

    assert!(
        text.contains("A restart of the daemon gives a new key"),
        "{text}"
    );
    assert!(text.contains("The new entry is empty"), "{text}");
}

#[test]
fn the_default_graphs_find_the_leader_by_key_and_address_it_by_nickname() {
    for graph in ["squad1", "squad2", "pair"] {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("defaults/graphs")
            .join(graph)
            .join("index.md");
        let text = fs::read_to_string(&path).unwrap();

        assert!(text.contains("whose key is not in `absent`"), "{graph}");
        assert!(text.contains("`.nickname` of the leader entry"), "{graph}");
    }
}

#[test]
fn the_no_gossip_stop_comes_before_the_no_session_key_stop() {
    let tmp = TempDir::new().unwrap();
    for skill in ["graph-up", "graph-down", "graph-leave", "graph-topology"] {
        let text = rendered_skill(tmp.path(), skill);
        let no_gossip = text.find("graph · no gossip").unwrap();
        let no_key = text.find("graph · no session key").unwrap();

        assert!(
            no_gossip < no_key,
            "{skill}: a session with no gossip says no key"
        );
    }
}

#[test]
fn the_restart_list_names_every_field_of_the_entry_block() {
    let tmp = TempDir::new().unwrap();
    let text = rendered_skill(tmp.path(), "graph-down");
    let block = text
        .split("```json\n")
        .nth(1)
        .and_then(|rest| rest.split("```").next())
        .unwrap();
    let fields: Vec<&str> = block
        .lines()
        .filter_map(|line| line.trim_start().strip_prefix('"'))
        .filter_map(|rest| rest.split('"').next())
        .collect();
    let flat = text.replace('\n', " ");
    let start = flat.find("merges the whole entry again").unwrap();
    let end = flat[start..].find("The nickname").unwrap();
    let list = &flat[start..start + end];

    assert!(
        fields.len() >= 9,
        "the block lists too few fields: {fields:?}"
    );
    for field in fields {
        assert!(
            list.contains(&format!("`{field}`")),
            "the restart list lacks {field}: {list}"
        );
    }
}

#[test]
fn the_entry_block_holds_each_field_that_a_bullet_documents() {
    let tmp = TempDir::new().unwrap();
    let text = rendered_skill(tmp.path(), "graph-down");
    let block = text
        .split("```json\n")
        .nth(1)
        .and_then(|rest| rest.split("```").next())
        .unwrap();

    for line in text.lines() {
        let Some(field) = line
            .strip_prefix("- `")
            .and_then(|rest| rest.split_once("` is"))
            .map(|(field, _)| field)
        else {
            continue;
        };
        assert!(block.contains(&format!("\"{field}\"")), "{field}: {block}");
    }
    assert!(block.contains("\"verified\""), "{block}");
    assert!(block.contains("\"leader\""), "{block}");
    assert!(block.contains("\"title\""), "{block}");
    assert!(block.contains("\"renamed_at\""), "{block}");
}

#[test]
fn the_session_check_stops_on_more_than_one_session_after_no_gossip() {
    let tmp = TempDir::new().unwrap();
    for skill in ["graph-up", "graph-down", "graph-leave", "graph-topology"] {
        let text = rendered_skill(tmp.path(), skill).replace('\n', " ");
        let none = text.find("graph · no gossip").unwrap();
        let many = text
            .find("If `sessions` has more than 1 entry")
            .unwrap_or_else(|| panic!("{skill}: no stop on many sessions"));
        let no_key = text.find("graph · no session key").unwrap();

        assert!(none < many && many < no_key, "{skill}: order of the stops");
    }
}

#[test]
fn every_skill_and_shared_file_keeps_prose_lines_within_80_characters() {
    let skills = Path::new(env!("CARGO_MANIFEST_DIR")).join("skills");
    let mut files = Vec::new();
    for entry in fs::read_dir(&skills).unwrap() {
        let path = entry.unwrap().path();
        if !path.is_dir() {
            continue;
        }
        if path.ends_with("shared") {
            for file in fs::read_dir(&path).unwrap() {
                files.push(file.unwrap().path());
            }
        } else {
            files.push(path.join("SKILL.md"));
        }
    }
    for file in files
        .iter()
        .filter(|file| file.extension().is_some_and(|ext| ext == "md"))
    {
        let text = fs::read_to_string(file).unwrap();
        let body = if text.starts_with("---\n") {
            text.splitn(3, "---\n").nth(2).unwrap()
        } else {
            &text
        };
        let mut fenced = false;
        for line in body.lines() {
            if line.trim_start().starts_with("```") {
                fenced = !fenced;
                continue;
            }

            assert!(
                fenced || line.chars().count() <= 80,
                "{}: {line}",
                file.display()
            );
        }
    }
}

#[test]
fn the_entry_block_says_that_it_shows_every_field() {
    let tmp = TempDir::new().unwrap();
    let text = rendered_skill(tmp.path(), "graph-down");

    assert!(
        text.contains("The block shows every field of an entry:\n\n```json"),
        "{text}"
    );
}

#[test]
fn the_session_check_looks_for_an_empty_sessions_list() {
    let tmp = TempDir::new().unwrap();
    let text = rendered_skill(tmp.path(), "graph-up").replace('\n', " ");

    assert!(
        text.contains("If the `sessions` list of the output is empty"),
        "{text}"
    );
}

#[test]
fn graph_up_does_not_offer_a_node_to_a_peer_that_joins_later() {
    let tmp = TempDir::new().unwrap();
    let text = rendered_skill(tmp.path(), "graph-up").replace('\n', " ");

    assert!(!text.contains("just joined"), "{text}");
    assert!(!text.contains("graph · waiting"), "{text}");
    assert!(
        text.contains("A peer that joins later is never offered any node"),
        "{text}"
    );
    assert!(text.contains("graph · short · $INSTANCE"), "{text}");
    let fixed = text.find("### Fixed-count nodes first").unwrap();
    let any = text.find("### `*` nodes").unwrap();
    assert!(fixed < any, "fixed-count nodes are offered first");
}

#[test]
fn graph_up_reports_each_short_node_even_with_spare_candidates() {
    let tmp = TempDir::new().unwrap();
    let text = rendered_skill(tmp.path(), "graph-up").replace('\n', " ");

    assert!(
        text.contains(
            "When no offer is open, and there is no more offer to send, print one line \
             for each short node, also when candidates are left"
        ),
        "{text}"
    );
    assert!(
        !text.contains("no candidate is left, a node can be short"),
        "{text}"
    );
}

#[test]
fn graph_up_sends_no_new_offer_without_its_candidates() {
    let tmp = TempDir::new().unwrap();
    // The paragraph is in a list item, so its lines have an indent.
    let text = rendered_skill(tmp.path(), "graph-up");
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");

    assert!(
        text.contains("If you no longer hold `$CANDIDATES` or `$ASKED`"),
        "{text}"
    );
    assert!(text.contains("send no new offer"), "{text}");
    assert!(
        text.contains("Never read the roster again for candidates in the middle of a run"),
        "{text}"
    );
}

/// The rendered skill with each run of white space as one space.
fn flat_skill(dir: &Path, skill: &str) -> String {
    rendered_skill(dir, skill)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn graph_up_detects_a_resume_before_it_holds_the_candidates() {
    let tmp = TempDir::new().unwrap();
    let text = flat_skill(tmp.path(), "graph-up");

    let resume = text.find("this is a resume").unwrap();
    let snapshot = text.find("agent-gossip peers --gossip").unwrap();
    assert!(resume < snapshot, "the resume check comes first");
    assert!(
        text.contains("A resume reads no roster for candidates, and sends no new offer"),
        "{text}"
    );
    assert!(
        text.contains("Only if the user explicitly asks for new offers"),
        "{text}"
    );
}

#[test]
fn graph_up_reports_short_nodes_on_a_resume_before_done() {
    let tmp = TempDir::new().unwrap();
    let text = flat_skill(tmp.path(), "graph-up");

    assert!(
        text.contains(
            "drive the open offers per the **Drive** section, report each short node \
             per the **Short nodes** section, also when no offer is open, then go to \
             **Done**"
        ),
        "{text}"
    );
    let report = text.find("## Short nodes").expect("a Short nodes section");
    let done = text.find("## Done").unwrap();
    let line = text.find("graph · short · $INSTANCE").unwrap();
    assert!(report < line && line < done, "{text}");
}

#[test]
fn graph_up_offers_star_nodes_only_after_the_fixed_offers_close() {
    let tmp = TempDir::new().unwrap();
    let text = flat_skill(tmp.path(), "graph-up");

    assert!(
        text.contains("only when no offer for a fixed-count node is open"),
        "{text}"
    );
    assert!(
        text.contains("An open offer does not fill a place here"),
        "{text}"
    );
}

#[test]
fn graph_up_says_what_wanted_is_for_a_request_for_all() {
    let tmp = TempDir::new().unwrap();
    let text = flat_skill(tmp.path(), "graph-up");

    assert!(
        text.contains("for all, the number of candidates that were offered the node"),
        "{text}"
    );
}

#[test]
fn graph_up_offers_places_to_candidates_and_not_to_any_free_peer() {
    let tmp = TempDir::new().unwrap();
    let text = flat_skill(tmp.path(), "graph-up");

    assert!(!text.contains("one free peer"), "{text}");
    assert!(
        text.contains("offers each open place to one candidate"),
        "{text}"
    );
}

#[test]
fn a_failed_offer_follows_the_rules_of_each_skill() {
    let tmp = TempDir::new().unwrap();
    for skill in ["graph-up", "graph-node-invite"] {
        let text = flat_skill(tmp.path(), skill);

        assert!(!text.contains("the place is open again"), "{skill}");
        let shared = text
            .find("the offer is over. Follow the rules for a failed offer below")
            .unwrap_or_else(|| panic!("{skill}: no shared rule"));
        let own = text.find("After a `failed` or `task_timeout`").unwrap();
        assert!(shared < own, "{skill}: the own rules follow");
    }
}

#[test]
fn graph_up_does_not_offer_to_a_nickname_that_two_candidates_share() {
    let tmp = TempDir::new().unwrap();
    let text = flat_skill(tmp.path(), "graph-up");

    assert!(
        text.contains(
            "If two candidates share a named nickname, print `graph · <peer> is not unique`"
        ),
        "{text}"
    );
}

#[test]
fn graph_node_invite_runs_only_when_the_user_asks() {
    let tmp = TempDir::new().unwrap();
    let text = flat_skill(tmp.path(), "graph-node-invite");

    assert!(
        text.contains("Run this skill only when the user asks for it"),
        "{text}"
    );
    assert!(
        text.contains("Never run it because a peer joined the gossip"),
        "{text}"
    );
}

#[test]
fn the_rename_broadcast_runs_in_bash_and_gives_the_receiver_valid_commands() {
    let tmp = TempDir::new().unwrap();
    let dir = tmp.path();
    let skill = rendered_skill(dir, "graph-rename");
    let command = bash_block(&skill, "## Rename", "a2a broadcast");
    let bin = stub(dir);

    let out = Command::new("bash")
        .args(["-c", &command])
        .env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
        .env("GOSSIP", "g1")
        .env("NICKNAME", "ann")
        .env("INSTANCE", "a1b2c3d")
        .env("TITLE", "billing")
        .env("RENAMED_AT", "1700000001")
        .output()
        .unwrap();

    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let args = fs::read_to_string(dir.join("args")).unwrap();
    let args: Vec<&str> = args.trim_end_matches('\0').split('\0').collect();
    let text = args[args.iter().position(|arg| *arg == "--text").unwrap() + 1];
    assert!(
        text.starts_with("graph a1b2c3d is now shown as billing"),
        "{text}"
    );
    let merge = text
        .split("--merge '")
        .nth(1)
        .and_then(|rest| rest.split('\'').next())
        .unwrap_or_else(|| panic!("no merge: {text}"));
    let json: Value =
        serde_json::from_str(merge).unwrap_or_else(|error| panic!("{error}: {merge}"));
    assert_eq!(
        json,
        serde_json::json!({"title": "billing", "renamed_at": 1_700_000_001})
    );
    assert!(
        text.contains("agent-graph graph node-rename --pid \"$PPID\" --name 'billing'"),
        "{text}"
    );
    assert!(text.contains("\"$NICKNAME\" --to 'ann' "), "{text}");
    assert!(
        text.find("starts with a letter or a digit").unwrap() < text.find("--merge").unwrap(),
        "the receiver checks the title first: {text}"
    );
    assert!(text.contains("only the shown name"), "{text}");
}

#[test]
fn graph_rename_runs_only_when_the_user_asks_and_reports_at_once() {
    let tmp = TempDir::new().unwrap();
    let text = flat_skill(tmp.path(), "graph-rename");

    assert!(
        text.contains("Run this skill only when the user asks for it"),
        "{text}"
    );
    assert!(
        text.contains("Print this line right after the broadcast"),
        "{text}"
    );
    assert!(text.contains("not yet <peer> <peer>"), "{text}");
    assert!(text.contains("by the key, never by the nickname"), "{text}");
    assert!(text.contains("stop waiting"), "{text}");
}

/// A join merge writes both fields as null, so a stale title cannot stay.
fn assert_clears_title(entry: &Value) {
    for field in ["title", "renamed_at"] {
        assert_eq!(entry.get(field), Some(&Value::Null), "{field}: {entry}");
    }
}

#[test]
fn the_founder_merge_and_the_restart_merge_write_the_title_fields() {
    let tmp = TempDir::new().unwrap();
    let text = flat_skill(tmp.path(), "graph-up");

    assert!(
        text.contains(r#""node":"<id>","title":null,"renamed_at":null,"joined_at""#),
        "{text}"
    );
    assert!(
        text.contains("Write `title` and `renamed_at` as null when the graph has none"),
        "{text}"
    );
}

#[test]
fn a_renamed_at_from_another_peer_is_checked_before_any_command() {
    let tmp = TempDir::new().unwrap();
    let rule = "digits only, at most 10, and not more than 86400 above `date +%s`";
    let meta = flat_skill(tmp.path(), "graph-down");
    assert!(meta.contains(rule), "{meta}");

    let rename = rendered_skill(tmp.path(), "graph-rename");
    let broadcast = bash_block(&rename, "## Rename", "a2a broadcast");
    let invite = rendered_skill(tmp.path(), "graph-node-invite");
    let brief = bash_block(&invite, "## Node offer", "a2a call");
    for (name, text) in [("broadcast", &broadcast), ("brief", &brief)] {
        let check = text
            .find("digits only, at most 10, and not more than 86400 above the output of date +%s")
            .unwrap_or_else(|| panic!("{name}: no renamed_at check"));
        let merge = text.rfind(r#"\"renamed_at\":$RENAMED_AT"#).unwrap();
        assert!(check < merge, "{name}: the check comes first");
        assert!(text.contains("nickname"), "{name}");
    }
    assert!(
        broadcast.contains("Check the nickname after --to the same way as the title"),
        "{broadcast}"
    );
    assert!(brief.contains("Check Inviter the same way"), "{brief}");
}

#[test]
fn the_rename_report_counts_answers_and_names_the_older_peers() {
    let tmp = TempDir::new().unwrap();
    let text = flat_skill(tmp.path(), "graph-rename");

    assert!(
        text.contains(
            "A peer switched if its entry has `title` `$TITLE` and `renamed_at` \
             `$RENAMED_AT`, or if its answer names both"
        ),
        "{text}"
    );
    assert!(text.contains("or restart the graph"), "{text}");
    assert!(
        text.contains("If `node-rename` fails, print `graph · statusline not updated`"),
        "{text}"
    );
}

#[test]
fn the_rename_answer_names_the_rename_that_it_answers() {
    let tmp = TempDir::new().unwrap();
    let rename = rendered_skill(tmp.path(), "graph-rename");
    let broadcast = bash_block(&rename, "## Rename", "a2a broadcast");

    assert!(
        broadcast.contains("shown as $TITLE · renamed at $RENAMED_AT\\\""),
        "{broadcast}"
    );
}

#[test]
fn a_failed_title_merge_stops_the_rename() {
    let tmp = TempDir::new().unwrap();
    let text = flat_skill(tmp.path(), "graph-rename");

    assert!(
        text.contains(
            "If `meta merge` fails, print its error line, then stop: run no \
             `node-rename` and send no broadcast"
        ),
        "{text}"
    );
    assert!(
        text.contains("If that merge fails, stop: run no node-rename and send no answer."),
        "{text}"
    );
}

#[test]
fn an_invitee_skips_the_title_steps_without_a_title() {
    let tmp = TempDir::new().unwrap();
    let invite = rendered_skill(tmp.path(), "graph-node-invite");
    let brief = bash_block(&invite, "## Node offer", "a2a call");

    assert!(
        brief.contains(
            "If no title counts, skip the rest of the title steps: your entry keeps title \
             and renamed_at null, and you run no node-rename."
        ),
        "{brief}"
    );
    assert!(
        brief.contains("the largest renamed_at, then the title that sorts first"),
        "{brief}"
    );
}

#[test]
fn a_new_renamed_at_that_no_receiver_accepts_stops_the_rename() {
    let tmp = TempDir::new().unwrap();
    let text = flat_skill(tmp.path(), "graph-rename");

    let rule = "If the value is more than 86400 above a new `date +%s`, no value fits: \
                every peer would reject it. Print this line, then stop, and change \
                nothing: run no `meta merge` and no `node-rename`, and send no \
                broadcast. Do not lower the value";
    assert!(text.contains(rule), "{text}");
    assert!(
        text.contains("graph · too soon · $TITLE · the last rename is ahead of this clock"),
        "{text}"
    );
    assert!(
        text.find(rule).unwrap() < text.find("## Rename").unwrap(),
        "the check comes before the first write"
    );
}
