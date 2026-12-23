//! The gossip of this session, through the `agent-gossip` CLI.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;
use std::{env, thread};

use agent_graph_topology::Gossip;
use anyhow::{Context, Result, anyhow, bail};
use serde::Deserialize;
use serde_json::{Value, json};

/// Runs one `agent-gossip` command and returns its stdout. The tests put a
/// room in memory behind it.
pub(crate) trait Run: Send + Sync {
    fn run(&self, args: &[&str]) -> Result<String>;
}

/// The `agent-gossip` binary on this machine.
#[derive(Debug)]
pub(crate) struct Binary;

impl Binary {
    /// On `PATH`, else beside this binary: a harness that a desktop starts has
    /// a short `PATH`, and both binaries install into one folder.
    fn find() -> Option<PathBuf> {
        let path = env::var_os("PATH").unwrap_or_default();
        let beside = env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(Path::to_path_buf));
        env::split_paths(&path)
            .chain(beside)
            .map(|dir| dir.join("agent-gossip"))
            .find(|file| file.is_file())
    }
}

impl Run for Binary {
    fn run(&self, args: &[&str]) -> Result<String> {
        let binary = Self::find().context(
            "agent-gossip is not installed: brew install agent-habilis/tap/agent-gossip, then agent-gossip plug",
        )?;
        let out = Command::new(binary)
            .args(args)
            .stdin(Stdio::null())
            .output()
            .context("cannot run agent-gossip")?;
        let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
        if out.status.success() {
            return Ok(stdout);
        }
        // A refused call is JSON on stdout; a usage error is text on stderr.
        let refused = serde_json::from_str::<Value>(&stdout)
            .ok()
            .and_then(|value| {
                let error = &value["error"];
                error["message"]
                    .as_str()
                    .or(error.as_str())
                    .map(str::to_string)
            });
        let reason = refused.unwrap_or_else(|| {
            String::from_utf8_lossy(&out.stderr)
                .trim()
                .trim_start_matches("error: ")
                .to_string()
        });
        bail!(
            "agent-gossip {}: {reason}",
            args[..args.len().min(2)].join(" ")
        )
    }
}

/// Which side of a task this session is on.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Direction {
    Sent,
    Received,
}

/// A task of this session, from `agent-gossip session`.
#[derive(Clone, Debug, Deserialize)]
pub(crate) struct Task {
    pub(crate) id: String,
    pub(crate) direction: Direction,
    #[serde(default)]
    pub(crate) label: Option<String>,
    /// The nickname of the other party.
    pub(crate) peer: String,
    pub(crate) state: String,
    /// The result waits for the approval of the initiator.
    #[serde(default)]
    pub(crate) review: bool,
}

impl Task {
    pub(crate) fn is_over(&self) -> bool {
        matches!(
            self.state.as_str(),
            "completed" | "failed" | "canceled" | "rejected"
        )
    }
}

#[derive(Debug, Deserialize)]
struct SessionRow {
    gossip: String,
    nickname: String,
    pubkey: String,
    #[serde(default)]
    tasks: Vec<Task>,
}

/// The membership of this session in its gossip.
pub(crate) struct Session<'run> {
    run: &'run dyn Run,
    gossip: String,
    pub(crate) nickname: String,
    pub(crate) pubkey: String,
    pub(crate) tasks: Vec<Task>,
}

impl<'run> Session<'run> {
    /// The gossip of the agent process `pid`, or `None` when it is in none.
    pub(crate) fn find(run: &'run dyn Run, pid: u32) -> Result<Option<Self>> {
        let out = parse(&run.run(&["session", "--session-pid", &pid.to_string()])?)?;
        let rows: Vec<SessionRow> = serde_json::from_value(out["sessions"].clone())
            .context("agent-gossip session printed an unknown shape: upgrade agent-gossip")?;
        Ok(rows.into_iter().next().map(|row| Self {
            run,
            gossip: row.gossip,
            nickname: row.nickname,
            pubkey: row.pubkey,
            tasks: row.tasks,
        }))
    }

    fn call(&self, command: &[&str], args: &[&str]) -> Result<String> {
        let identity = ["--gossip", &self.gossip, "--nickname", &self.nickname];
        self.run.run(&[command, &identity, args].concat())
    }

    pub(crate) fn room(&self) -> Result<Room> {
        Ok(Room {
            meta: parse(&self.call(&["meta", "get"], &[])?)?,
            roster: parse(&self.call(&["peers"], &[])?)?,
        })
    }

    /// Read the room until `ready`, because a merge of a peer can arrive after
    /// the message that tells of it. Returns the last read either way.
    pub(crate) fn room_when(&self, pause: Duration, ready: impl Fn(&Room) -> bool) -> Result<Room> {
        for _ in 0..5 {
            let room = self.room()?;
            if ready(&room) {
                return Ok(room);
            }
            thread::sleep(pause);
        }
        self.room()
    }

    /// Patch the own meta entry.
    pub(crate) fn merge_meta(&self, patch: &Value) -> Result<()> {
        self.call(&["meta", "merge"], &["--merge", &patch.to_string()])?;
        Ok(())
    }

    /// Patch the own slice of the shared state.
    pub(crate) fn merge_state(&self, patch: &Value) -> Result<()> {
        self.call(&["state", "merge"], &["--merge", &patch.to_string()])?;
        Ok(())
    }

    /// The slice of the shared state that the member `key` wrote.
    pub(crate) fn state_of(&self, key: &str) -> Result<Value> {
        let mut state = parse(&self.call(&["state", "get"], &[])?)?;
        Ok(state["document"][key].take())
    }

    pub(crate) fn broadcast(&self, text: &str) -> Result<()> {
        self.call(&["a2a", "broadcast"], &["--text", text])?;
        Ok(())
    }

    /// Open a task to `peer`.
    pub(crate) fn open_task(&self, peer: &str, label: &str, text: &str) -> Result<()> {
        self.call(
            &["a2a", "call"],
            &["--to", peer, "--label", label, "--text", text],
        )?;
        Ok(())
    }

    /// Approve the result of a task that this session opened.
    pub(crate) fn approve(&self, task: &Task) -> Result<()> {
        self.call(
            &["a2a", "call"],
            &["--to", &task.peer, "--task-id", &task.id, "--approve"],
        )?;
        Ok(())
    }

    /// Ask for a change of the result of a task that this session opened.
    pub(crate) fn follow_up(&self, task: &Task, text: &str) -> Result<()> {
        self.call(
            &["a2a", "call"],
            &["--to", &task.peer, "--task-id", &task.id, "--text", text],
        )?;
        Ok(())
    }

    pub(crate) fn cancel(&self, task: &Task) -> Result<()> {
        self.call(
            &["a2a", "call"],
            &[
                "--to",
                &task.peer,
                "--method",
                "CancelTask",
                "--task-id",
                &task.id,
            ],
        )?;
        Ok(())
    }

    /// Accept a task that a peer opened.
    pub(crate) fn accept(&self, task: &Task, text: &str) -> Result<()> {
        self.call(
            &["a2a", "status"],
            &[
                "--task-id",
                &task.id,
                "--state",
                "working",
                "--text",
                text,
                "--progress",
                "10",
            ],
        )?;
        Ok(())
    }

    /// Decline a task that a peer opened, or give it up.
    pub(crate) fn decline(&self, task: &Task, reason: &str) -> Result<()> {
        self.call(
            &["a2a", "status"],
            &["--task-id", &task.id, "--state", "failed", "--text", reason],
        )?;
        Ok(())
    }

    /// Return the result of a task that a peer opened.
    pub(crate) fn hand_in(&self, task: &Task, text: &str) -> Result<()> {
        self.call(
            &["a2a", "artifact"],
            &["--task-id", &task.id, "--text", text],
        )?;
        Ok(())
    }
}

fn parse(text: &str) -> Result<Value> {
    serde_json::from_str(text).context("agent-gossip printed no JSON: upgrade agent-gossip")
}

/// One read of the meta document and the roster.
#[derive(Debug)]
pub(crate) struct Room {
    pub(crate) meta: Value,
    pub(crate) roster: Value,
}

impl Room {
    pub(crate) fn graphs(&self) -> Gossip {
        Gossip::new(self.meta.clone(), self.roster.clone())
    }

    pub(crate) fn entry(&self, key: &str) -> &Value {
        &self.meta["document"][key]
    }

    /// The entries of `instance`, by session key, sorted by nickname. The entry
    /// of a peer that died or went quiet is history, so it is not here.
    pub(crate) fn entries_of(&self, instance: &str) -> Vec<(&str, &Value)> {
        let absent = self.meta["absent"].as_array();
        let mut entries: Vec<(&str, &Value)> = self.meta["document"]
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(key, entry)| {
                entry["instance"] == instance
                    && !absent.is_some_and(|absent| absent.contains(&json!(key)))
            })
            .map(|(key, entry)| (key.as_str(), entry))
            .collect();
        entries.sort_by_key(|&(key, _)| (self.nickname_of(key), key));
        entries
    }

    /// The rows of the other members, as (session key, nickname, quiet).
    pub(crate) fn peers(&self) -> impl Iterator<Item = (&str, &str, bool)> {
        self.roster["peers"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|row| {
                Some((
                    row["pubkey"].as_str()?,
                    row["nickname"].as_str()?,
                    row["quiet"].as_bool().unwrap_or(false),
                ))
            })
    }

    /// The session key of the one peer with this nickname. A task names its
    /// peer by nickname, and two peers can share one.
    pub(crate) fn key_of(&self, nickname: &str) -> Result<&str> {
        let mut keys = self.peers().filter(|(_, name, _)| *name == nickname);
        let (key, _, _) = keys
            .next()
            .ok_or_else(|| anyhow!("{nickname} is not in the gossip"))?;
        if keys.next().is_some() {
            bail!("{nickname} is not unique in the gossip");
        }
        Ok(key)
    }

    /// The nickname of a member: the roster row of its key, else what its entry
    /// says. The roster has no row for this session.
    pub(crate) fn nickname_of<'room>(&'room self, key: &'room str) -> &'room str {
        self.peers()
            .find(|(peer, _, _)| *peer == key)
            .map(|(_, nickname, _)| nickname)
            .or_else(|| self.entry(key)["nickname"].as_str())
            .unwrap_or_else(|| key.get(..8).unwrap_or(key))
    }
}
