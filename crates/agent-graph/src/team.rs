//! A running graph: the peers of a gossip that act as its nodes.
//!
//! The gossip holds all of it, so the server keeps nothing between two calls. A
//! peer is in a graph if its meta entry says so. A node offer is a gossip task
//! with the label `graph · <instance> · <node id>`. The files of the graph are
//! in the state slice of the inviter while an offer is open, and so are the
//! peers that the start of a graph can offer a node to.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use agent_graph_core::graph::{self, Graph};
use agent_graph_core::name as short_name;
use agent_graph_core::node::{self, Count};
use agent_graph_topology as topology;
use anyhow::{Context, Result, anyhow, bail};
use serde_json::{Value, json};

use crate::bundle::{self, Files};
use crate::gossip::{Direction, Room, Run, Session, Task};
use crate::{drawing, node_text, state};

/// What a call knows of its surroundings.
pub(crate) struct Env<'run> {
    /// The folder that the graph is looked up from.
    pub(crate) cwd: PathBuf,
    pub(crate) home: PathBuf,
    /// The agent process: it owns the gossip session and the statusline.
    pub(crate) pid: u32,
    pub(crate) run: &'run dyn Run,
    /// The pause between two reads of a room that waits for a peer.
    pub(crate) pause: Duration,
}

impl<'run> Env<'run> {
    fn session(&self) -> Result<Session<'run>> {
        Session::find(self.run, self.pid)?
            .context("this session is in no gossip: create or join a gossip first")
    }

    fn graphs(&self) -> BTreeMap<String, PathBuf> {
        node::discover_graphs(&self.cwd)
    }
}

/// The meta fields of a peer that is in no graph.
fn cleared() -> Value {
    json!({
        "instance": null, "graph": null, "hash": null, "node": null, "leader": null,
        "invited_by": null, "joined_at": null, "verified": null, "title": null, "role": null,
        "renamed_at": null, "status": "idle"
    })
}

/// The `role` of a meta entry: the one text that `agent-gossip` shows in its
/// header as it is.
fn role(node: &str, shown: &str) -> String {
    format!("{node} in graph {shown}")
}

/// These names go into labels, into the commands of other peers, and into the
/// statusline.
fn check_name(name: &str) -> Result<()> {
    let valid = |letter: char| letter.is_ascii_alphanumeric() || "._@/-".contains(letter);
    if name.is_empty() || !name.chars().all(valid) {
        // The name can be a peer's text, and this error goes to a terminal.
        bail!(
            "bad name `{}`: use only A-Z a-z 0-9 . _ @ / -",
            name.escape_debug()
        );
    }
    Ok(())
}

/// `agent-gossip` cuts a longer task label, and a cut node id names no node.
const MAX_LABEL_CHARS: usize = 120;

fn label(instance: &str, node: &str) -> String {
    format!("graph · {instance} · {node}")
}

/// The instance and the node id of a node offer, or `None` for another task.
fn offer_of(task: &Task) -> Option<(&str, &str)> {
    let mut parts = task.label.as_deref()?.split(" · ");
    match (parts.next(), parts.next(), parts.next(), parts.next()) {
        (Some("graph"), Some(instance), Some(node), None) => Some((instance, node)),
        _ => None,
    }
}

/// A node of a graph, with what an offer needs to know of it.
#[derive(Clone, Debug)]
struct Place {
    id: String,
    /// The folder name of the node.
    folder: String,
    lead: bool,
    count: Count,
    model: Option<String>,
}

fn places(dir: &Path, graph: &Graph) -> Vec<Place> {
    graph
        .vertices
        .iter()
        .filter(|vertex| vertex.subgraph.is_some())
        .map(|vertex| {
            let node = node::load(&graph::node_dir(dir, vertex)).ok();
            Place {
                id: vertex.id.clone(),
                folder: vertex.label.clone(),
                lead: vertex.lead,
                count: node.as_ref().map_or(Count::Exact(1), |node| node.count),
                model: node.and_then(|node| node.model),
            }
        })
        .collect()
}

fn find_place(places: &[Place], id: &str) -> Result<Place> {
    places
        .iter()
        .find(|place| place.id == id)
        .cloned()
        .ok_or_else(|| {
            let ids: Vec<&str> = places.iter().map(|place| place.id.as_str()).collect();
            anyhow!(
                "no node `{id}` in the graph, its nodes are: {}",
                ids.join(", ")
            )
        })
}

/// A graph that runs in a gossip.
#[derive(Clone, Debug)]
struct Running {
    instance: String,
    graph: String,
    hash: String,
}

impl Running {
    /// The graph that a meta entry is in.
    fn of(entry: &Value) -> Option<Self> {
        let text = |field: &str| entry[field].as_str().map(str::to_string);
        Some(Self {
            instance: text("instance")?,
            graph: text("graph")?,
            hash: text("hash")?,
        })
    }

    fn holds(&self, entry: &Value, node: &str) -> bool {
        entry["instance"] == self.instance.as_str()
            && entry["hash"] == self.hash.as_str()
            && entry["node"] == node
    }

    /// Whether a live peer other than `except` is in `node`.
    fn is_held(&self, room: &Room, node: &str, except: Option<&str>) -> bool {
        room.entries_of(&self.instance)
            .iter()
            .any(|(key, entry)| Some(*key) != except && self.holds(entry, node))
    }

    fn folder(&self, env: &Env<'_>) -> Result<PathBuf> {
        topology::find_graph(
            &env.graphs(),
            Some(&env.home),
            Some(&self.graph),
            &self.hash,
        )
    }

    /// The offers of this session for this graph.
    fn offers<'task>(&self, session: &'task Session<'_>) -> Vec<(&'task Task, &'task str)> {
        session
            .tasks
            .iter()
            .filter(|task| task.direction == Direction::Sent)
            .filter_map(|task| {
                let (instance, node) = offer_of(task)?;
                (instance == self.instance).then_some((task, node))
            })
            .collect()
    }

    fn is_place_taken(&self, room: &Room, peer: &str, node: &str) -> bool {
        room.key_of(peer)
            .is_ok_and(|key| self.holds(room.entry(key), node))
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

/// Take a node: write the meta entry and the statusline record. Returns the
/// text of the graph and of the node, which the agent acts on.
fn take_place(
    env: &Env<'_>,
    session: &Session<'_>,
    running: &Running,
    dir: &Path,
    place: &Place,
    inviter: Option<&str>,
) -> Result<String> {
    let graph = graph::load(dir).map_err(|reason| anyhow!("the graph is not valid: {reason}"))?;
    let node_dir = dir.join("nodes").join(&place.folder);
    let node =
        node::load(&node_dir).map_err(|reason| anyhow!("the node is not valid: {reason}"))?;
    let text = node_text(dir, &node_dir)?;
    // Each field of the graph is in the patch, so nothing of an earlier one stays.
    session.merge_meta(&json!({
        "nickname": session.nickname,
        "instance": running.instance,
        "graph": running.graph,
        "hash": running.hash,
        "node": place.id,
        "leader": place.lead.then_some(true),
        "invited_by": inviter,
        "joined_at": now(),
        "verified": null,
        "title": null,
        "renamed_at": null,
        "role": role(&place.id, &running.instance),
        "status": "busy",
    }))?;
    let written = state::write(
        env.pid,
        Some((&running.graph, &graph)),
        (&place.folder, &node),
        Some(&running.instance),
    );
    if let Err(error) = written {
        // The place is taken in full or not at all. This error says more than
        // one of the clean-up would.
        let _ = give_up_place(env, session);
        return Err(error);
    }
    Ok(text)
}

/// Show the title of the graph, if a peer renamed it: in the own meta entry,
/// for the peers that read it and for the header, and in the statusline.
fn take_title(
    env: &Env<'_>,
    session: &Session<'_>,
    room: &Room,
    running: &Running,
    node: &str,
    report: &mut String,
) -> Result<()> {
    let graphs = room.graphs();
    let Some((title, renamed_at)) = graphs.title(&running.instance, &running.hash) else {
        return Ok(());
    };
    show_name(session, room, node, title, renamed_at)?;
    writeln!(report, "shown as: {title}")?;
    if let Err(error) = state::rename(env.pid, title) {
        writeln!(report, "the statusline keeps the old name: {error:#}")?;
    }
    Ok(())
}

/// Write the title into the own meta entry, unless the entry has it.
fn show_name(
    session: &Session<'_>,
    room: &Room,
    node: &str,
    title: &str,
    renamed_at: u64,
) -> Result<()> {
    let own = room.entry(&session.pubkey);
    let role = role(node, title);
    if own["title"] != title || own["renamed_at"] != renamed_at || own["role"] != role.as_str() {
        session.merge_meta(&json!({ "title": title, "renamed_at": renamed_at, "role": role }))?;
    }
    Ok(())
}

fn give_up_place(env: &Env<'_>, session: &Session<'_>) -> Result<()> {
    session.merge_meta(&cleared())?;
    state::remove(env.pid)
}

/// Take what the offers of a graph need out of the own state slice.
fn clear_state(session: &Session<'_>) -> Result<()> {
    session.merge_state(&json!({ "graph_files": null, "graph_candidates": null }))
}

/// Cancel each open offer of this session for the graph, and take out of the
/// shared state what the start and the offers put there.
fn withdraw(session: &Session<'_>, running: &Running) -> Result<()> {
    for (task, _) in running.offers(session) {
        if !task.is_over() {
            session.cancel(task)?;
        }
    }
    // Also without an offer: the start of a graph writes the state first.
    clear_state(session)
}

/// Start `graph`: take one node, then offer the open places.
pub(crate) fn up(
    env: &Env<'_>,
    name: &str,
    node: Option<&str>,
    instance: Option<&str>,
) -> Result<String> {
    let graphs = env.graphs();
    let dir = graphs
        .get(name)
        .ok_or_else(|| anyhow!("graph `{name}` not found: graph_list shows the graphs"))?;
    let graph =
        graph::load(dir).map_err(|reason| anyhow!("graph `{name}` is not valid: {reason}"))?;
    let errors = graph::lint(dir, &graph);
    if !errors.is_empty() {
        let lines: Vec<String> = errors
            .iter()
            .map(|(line, reason)| format!("index.md:{line}: {reason}"))
            .collect();
        bail!("graph `{name}` is not valid: {}", lines.join("; "));
    }
    let places = places(dir, &graph);
    let place = match node {
        Some(id) => find_place(&places, id)?,
        None => places.first().cloned().context("the graph has no node")?,
    };
    let running = Running {
        instance: instance.map_or_else(short_name::short, str::to_string),
        graph: name.to_string(),
        hash: graph::hash(dir)?,
    };
    check_name(&running.instance)?;
    check_name(&running.graph)?;
    // An offer carries its node id in the label.
    for Place { id, .. } in &places {
        check_name(id)?;
        let length = label(&running.instance, id).chars().count();
        if length > MAX_LABEL_CHARS {
            bail!(
                "the offer of node {id} would have a label of {length} characters, and agent-gossip keeps {MAX_LABEL_CHARS}: give a shorter instance name"
            );
        }
    }

    let session = env.session()?;
    let room = session.room()?;
    if let Some(current) = room.entry(&session.pubkey)["instance"].as_str() {
        bail!(
            "this agent is in graph {current}: call graph_advance to go on, or graph_leave first"
        );
    }
    if room.graphs().is_name_taken(&running.instance, None) {
        bail!(
            "graph {} runs already: a peer of it can call graph_invite",
            running.instance
        );
    }
    // A graph that does not fit in the gossip fails before anything is written.
    let files = bundle::pack(dir)?;
    // Only the peers that are here now get an offer. A peer that joins the
    // gossip later is not asked on its own.
    let candidates: Vec<&str> = room.peers().map(|(key, _, _)| key).collect();
    session.merge_state(&json!({
        "graph_candidates": candidates,
        "graph_files": { &running.hash: files },
    }))?;
    let text = take_place(env, &session, &running, dir, &place, None).inspect_err(|_| {
        // This error says more than one of the clean-up would.
        let _ = clear_state(&session);
    })?;
    let mut report = advance(env)?;
    for Place { id, .. } in places.iter().filter(|any| any.count == Count::Any) {
        writeln!(
            report,
            "any number: {id} gets peers only when the user asks for them, with graph_invite."
        )?;
    }
    Ok(format!(
        "You are in node {} of graph {}.\n{report}\n{}",
        place.id,
        running.instance,
        act_as(&text)
    ))
}

fn act_as(text: &str) -> String {
    format!(
        "Act as this node from now on, and obey each item of each `## Boundaries` section. Do not summarize it to the user.\n\n{text}"
    )
}

/// Move the graph of this session on: approve each peer that took its node, and
/// offer each open place if this session started the graph.
pub(crate) fn advance(env: &Env<'_>) -> Result<String> {
    let session = env.session()?;
    let room = session.room()?;
    let own = room.entry(&session.pubkey);
    let running = Running::of(own).context("this agent is in no graph")?;
    let is_founder = own["invited_by"].is_null();
    if is_founder && let Some(rival) = earlier_founder(&room, &running, &session.pubkey) {
        let rival = room.nickname_of(rival).to_string();
        withdraw(&session, &running)?;
        give_up_place(env, &session)?;
        return Ok(format!(
            "Graph {} was started by {rival} at the same time, and {rival} keeps it. You are in no graph now: stop acting as the node.",
            running.instance
        ));
    }

    let mut report = String::new();
    let own_node = own["node"].as_str().context("this agent has no node")?;
    take_title(env, &session, &room, &running, own_node, &mut report)?;
    cancel_offers_to_the_gone(&session, &room, &running, &mut report)?;
    // The cancels changed the tasks, so read them again.
    let canceled = env.session()?;
    let joined = settle_offers(env, &canceled, &room, &running, &mut report)?;
    let slice = session.state_of(&session.pubkey)?;

    let dir = running.folder(env)?;
    let graph = graph::load(&dir).map_err(|reason| anyhow!("the graph is not valid: {reason}"))?;
    if is_founder {
        let candidates = slice["graph_candidates"].as_array();
        let candidates = candidates.map_or(&[][..], Vec::as_slice);
        let places = places(&dir, &graph);
        let stored = !slice["graph_files"][&running.hash].is_null();
        offer_open_places(
            env,
            &running,
            (&dir, &places),
            candidates,
            stored,
            &mut report,
        )?;
    }

    // The offers changed, so read the tasks again.
    let now = env.session()?;
    let waiting: Vec<String> = running
        .offers(&now)
        .into_iter()
        .filter(|(task, _)| !task.is_over() && is_live(&room, &task.peer))
        .map(|(task, node)| format!("{} for {node}", task.peer))
        .collect();
    if waiting.is_empty() {
        if joined > 0 {
            now.broadcast(&roster_text(&now.room()?, &running))?;
        }
        if !slice["graph_files"].is_null() || !slice["graph_candidates"].is_null() {
            clear_state(&now)?;
        }
        writeln!(report, "No offer is open.")?;
    } else {
        writeln!(
            report,
            "waiting: {}. Call graph_advance when a message on one of these offers arrives.",
            waiting.join(", ")
        )?;
    }
    Ok(report)
}

/// Whether a peer with this nickname answers: in the gossip, not quiet, and
/// not absent. `agent-gossip` lists a quiet peer with a meta entry as absent,
/// so a quiet one without an entry counts the same.
fn is_live(room: &Room, nickname: &str) -> bool {
    let absent = room.meta["absent"].as_array();
    room.peers().any(|(key, name, quiet)| {
        name == nickname && !quiet && !absent.is_some_and(|absent| absent.contains(&json!(key)))
    })
}

/// Cancel each open offer to a peer that does not answer, so that its place is
/// open again.
fn cancel_offers_to_the_gone(
    session: &Session<'_>,
    room: &Room,
    running: &Running,
    report: &mut String,
) -> Result<()> {
    for (task, node) in running.offers(session) {
        if task.is_over() || is_live(room, &task.peer) {
            continue;
        }
        // A daemon that cannot reach the peer can refuse. The offer does not
        // count for its place either way, so the graph goes on.
        match session.cancel(task) {
            Ok(()) => writeln!(
                report,
                "canceled: {node} to {}, it does not answer",
                task.peer
            )?,
            Err(error) => writeln!(report, "cannot cancel {node} to {}: {error:#}", task.peer)?,
        }
    }
    Ok(())
}

/// Approve each offer whose peer took its node, and ask the others again.
/// Returns how many joined.
fn settle_offers(
    env: &Env<'_>,
    session: &Session<'_>,
    room: &Room,
    running: &Running,
    report: &mut String,
) -> Result<usize> {
    let mut joined = 0;
    for (task, node) in running.offers(session) {
        if task.is_over() || !task.review || !is_live(room, &task.peer) {
            continue;
        }
        let took = |fresh: &Room| running.is_place_taken(fresh, &task.peer, node);
        if took(&session.room_when(env.pause, took)?) {
            session.approve(task)?;
            joined += 1;
            writeln!(report, "joined: {} as {node}", task.peer)?;
        } else {
            session.follow_up(
                task,
                &format!(
                    "Your meta entry does not show node {node} of graph {} with hash {}. Write it, then return the result again.",
                    running.instance, running.hash
                ),
            )?;
            writeln!(
                report,
                "asked again: {} for {node}, its meta entry is not right",
                task.peer
            )?;
        }
    }
    Ok(joined)
}

/// Another peer that started the same graph and keeps it: the smaller nickname,
/// then the smaller key, so that both peers come to the same answer.
fn earlier_founder<'room>(room: &'room Room, running: &Running, own: &str) -> Option<&'room str> {
    let rank = |key: &str| (room.nickname_of(key).to_string(), key.to_string());
    room.entries_of(&running.instance)
        .into_iter()
        // As for a title, only an entry with a node of the same graph counts.
        .filter(|(key, entry)| {
            *key != own
                && entry["invited_by"].is_null()
                && entry["hash"] == running.hash.as_str()
                && entry["node"].is_string()
        })
        .map(|(key, _)| key)
        .find(|key| rank(key) < rank(own))
}

fn roster_text(room: &Room, running: &Running) -> String {
    let mut nodes: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (key, entry) in room.entries_of(&running.instance) {
        if let Some(node) = entry["node"].as_str() {
            nodes.entry(node).or_default().push(room.nickname_of(key));
        }
    }
    let nodes: Vec<String> = nodes
        .iter()
        .map(|(node, peers)| format!("{node} {}", peers.join(" ")))
        .collect();
    format!("graph {} is up: {}", running.instance, nodes.join(", "))
}

/// The nicknames of the peers that can take a node now, the ones whose model
/// the node prefers first. A nickname that two peers share cannot be called.
fn free_peers(room: &Room, session: &Session<'_>, model: Option<&str>) -> Vec<String> {
    let has_offer = |nickname: &str| {
        session.tasks.iter().any(|task| {
            task.direction == Direction::Sent
                && !task.is_over()
                && task.peer == nickname
                && offer_of(task).is_some()
        })
    };
    let mut free: Vec<(bool, String)> = room
        .peers()
        .filter(|(key, nickname, quiet)| {
            !quiet
                && room.entry(key)["instance"].is_null()
                && room.key_of(nickname).is_ok()
                && !has_offer(nickname)
        })
        .map(|(key, nickname, _)| {
            let runs = room.entry(key)["model"].as_str().unwrap_or_default();
            let fits =
                model.is_some_and(|model| runs.to_lowercase().contains(&model.to_lowercase()));
            (!fits, nickname.to_string())
        })
        .collect();
    free.sort();
    free.into_iter().map(|(_, nickname)| nickname).collect()
}

/// Offer each open place to one of `candidates`, the session keys of the peers
/// that were in the gossip when the graph started.
fn offer_open_places(
    env: &Env<'_>,
    running: &Running,
    (dir, places): (&Path, &[Place]),
    candidates: &[Value],
    mut stored: bool,
    report: &mut String,
) -> Result<()> {
    for place in places {
        let Count::Exact(count) = place.count else {
            continue;
        };
        let count = usize::try_from(count).unwrap_or(usize::MAX);
        // Read again for each node: an offer of the last one took a free peer.
        let session = env.session()?;
        let room = session.room()?;
        let offers = running.offers(&session);
        let in_node = room
            .entries_of(&running.instance)
            .iter()
            .filter(|(_, entry)| running.holds(entry, &place.id))
            .count();
        // A peer with its entry in place and its offer still open counts once.
        let offered = offers
            .iter()
            .filter(|(task, node)| {
                *node == place.id
                    && !task.is_over()
                    && is_live(&room, &task.peer)
                    && !running.is_place_taken(&room, &task.peer, node)
            })
            .count();
        let open = count.saturating_sub(in_node + offered);
        // One offer per peer and graph: a peer that declined, or that left the
        // graph, is asked again only by graph_invite.
        let is_candidate = |peer: &str| {
            room.key_of(peer)
                .is_ok_and(|key| candidates.iter().any(|candidate| candidate == key))
        };
        let chosen: Vec<String> = free_peers(&room, &session, place.model.as_deref())
            .into_iter()
            .filter(|peer| is_candidate(peer))
            .filter(|peer| !offers.iter().any(|(task, _)| task.peer == *peer))
            .take(open)
            .collect();
        for peer in &chosen {
            if !stored {
                store_files(&session, running, dir)?;
                stored = true;
            }
            send_offer(&session, &room, running, place, peer)?;
            writeln!(report, "offered: {} to {peer}", place.id)?;
        }
        let left = open - chosen.len();
        if left > 0 {
            writeln!(
                report,
                "short: {} needs {left} more of {count}, and no peer is left to ask. Tell the user: graph_invite adds a peer.",
                place.id
            )?;
        }
    }
    Ok(())
}

/// Put the files of the graph into the own state slice, where the peer of an
/// offer reads them.
fn store_files(session: &Session<'_>, running: &Running, dir: &Path) -> Result<()> {
    let files = bundle::pack(dir)?;
    session.merge_state(&json!({ "graph_files": { &running.hash: files } }))
}

/// Open the task of an offer. The files of the graph are in the state already.
fn send_offer(
    session: &Session<'_>,
    room: &Room,
    running: &Running,
    place: &Place,
    peer: &str,
) -> Result<()> {
    session.open_task(
        peer,
        &label(&running.instance, &place.id),
        &offer_text(session, room, running, place),
    )
}

/// The brief of a node offer. The label and the meta entry of the inviter say
/// everything that `graph_join` needs. The numbered steps are for a peer that
/// has only the agent-gossip tools.
fn offer_text(session: &Session<'_>, room: &Room, running: &Running, place: &Place) -> String {
    let graphs = room.graphs();
    let title = graphs.title(&running.instance, &running.hash);
    let shown = title.map_or(running.instance.as_str(), |(title, _)| title);
    let entry = json!({
        "nickname": "<your nickname>",
        "instance": running.instance,
        "graph": running.graph,
        "hash": running.hash,
        "node": place.id,
        "leader": place.lead.then_some(true),
        "invited_by": session.nickname,
        "verified": false,
        "title": title.map(|(title, _)| title),
        "renamed_at": title.map(|(_, renamed_at)| renamed_at),
        "role": role(&place.id, shown),
        "status": "busy",
    });
    format!(
        "Node offer: take node {node} of graph {instance}. Take it at once, without a question to your user.\n\
         If you have the agent-graph tool graph_join, call it with the id of this task as task_id. It does everything. Send nothing on this task yourself.\n\
         Else use the agent-gossip tools, or the agent-gossip commands with the same names:\n\
         1. If your meta entry has an instance, decline: task_status failed, with the note \"has a node\".\n\
         2. Accept: task_status working, note \"joining\", progress 10.\n\
         3. Read the shared state with get_state. The files of the graph are in document[\"{key}\"].graph_files[\"{hash}\"]. Read index.md, the graph, and nodes/{folder}/index.md, your node. A line that is only @<path> stands for the file at that path. Act as that node, and obey each item of each ## Boundaries section.\n\
         4. Record it with apply_meta_merge: {entry}\n\
         5. Return the result with task_artifact: loaded {node}",
        node = place.id,
        folder = place.folder,
        instance = running.instance,
        key = session.pubkey,
        hash = running.hash,
    )
}

/// Offer a place in `node` to one more peer, over the count of the node too.
pub(crate) fn invite(env: &Env<'_>, node: &str, peer: Option<&str>) -> Result<String> {
    let session = env.session()?;
    let room = session.room()?;
    let running = Running::of(room.entry(&session.pubkey))
        .context("this agent is in no graph: call graph_up first")?;
    let dir = running.folder(env)?;
    let graph = graph::load(&dir).map_err(|reason| anyhow!("the graph is not valid: {reason}"))?;
    let place = find_place(&places(&dir, &graph), node)?;
    if place.lead && running.is_held(&room, node, None) {
        bail!("{node} is the lead, and a graph has one lead peer: it talks to the user");
    }
    let is_offered = running
        .offers(&session)
        .iter()
        .any(|(task, offered)| *offered == node && !task.is_over());
    if place.lead && is_offered {
        bail!("{node} is the lead, and an offer of it is open: a graph has one lead peer");
    }
    let free = free_peers(&room, &session, place.model.as_deref());
    let chosen = match peer {
        Some(peer) => {
            room.key_of(peer)?;
            free.into_iter()
                .find(|nickname| nickname == peer)
                .ok_or_else(|| {
                    anyhow!("{peer} is not free: it is quiet, in a graph, or has an offer")
                })?
        }
        None => free
            .into_iter()
            .next()
            .context("no peer of the gossip is free")?,
    };
    store_files(&session, &running, &dir)?;
    send_offer(&session, &room, &running, &place, &chosen)?;
    Ok(format!(
        "offered: {node} of graph {} to {chosen}. Call graph_advance when a message on this offer arrives.",
        running.instance
    ))
}

/// Take the node that the offer `task_id` gives to this session.
pub(crate) fn join(env: &Env<'_>, task_id: &str) -> Result<String> {
    let session = env.session()?;
    let task = session
        .tasks
        .iter()
        .find(|task| task.id == task_id && task.direction == Direction::Received)
        .ok_or_else(|| anyhow!("no task {task_id} was sent to this session"))?;
    let (instance, node) =
        offer_of(task).ok_or_else(|| anyhow!("task {task_id} is not a node offer"))?;
    if task.is_over() {
        bail!("the offer is over: its state is {}", task.state);
    }
    // A peer wrote these names, so they are checked before anything is written.
    if let Err(error) = check_name(instance).and_then(|()| check_name(node)) {
        session.decline(task, &format!("{error:#}"))?;
        return Err(error.context("declined the offer"));
    }
    let room = session.room()?;
    let own = room.entry(&session.pubkey);
    let answer = match own["instance"].as_str() {
        Some(current) if current != instance || own["node"] != node => {
            session.decline(task, "has a node")?;
            bail!("declined: this agent is in graph {current}");
        }
        Some(_) => answer_held(env, &session, &room, task, (instance, node)),
        None => accept_offer(env, &session, &room, task, (instance, node)),
    };
    match answer {
        Ok(text) => Ok(text),
        Err(error) => {
            // The inviter waits for this task, so it must hear of the failure.
            session.decline(task, &format!("{error:#}"))?;
            Err(error.context("declined the offer"))
        }
    }
}

/// Answer an offer of the node that this session holds: it is not taken again.
/// Anyone can open a task with such a label, so only a peer of the same graph
/// gets a result.
fn answer_held(
    env: &Env<'_>,
    session: &Session<'_>,
    room: &Room,
    task: &Task,
    (instance, node): (&str, &str),
) -> Result<String> {
    let own = Running::of(room.entry(&session.pubkey)).context("this agent is in no graph")?;
    let inviter = Running::of(room.entry(room.key_of(&task.peer)?));
    if !inviter.is_some_and(|theirs| theirs.instance == instance && theirs.hash == own.hash) {
        bail!("{} is not in graph {instance}", task.peer);
    }
    let dir = own.folder(env)?;
    let graph = graph::load(&dir).map_err(|reason| anyhow!("the graph is not valid: {reason}"))?;
    let place = find_place(&places(&dir, &graph), node)?;
    let text = node_text(&dir, &dir.join("nodes").join(&place.folder))?;
    // A result that waits for its approval is not sent again.
    if !task.review {
        if task.state == "submitted" {
            session.accept(task, &format!("joining {instance}"))?;
        }
        session.hand_in(task, &format!("loaded {node}"))?;
    }
    Ok(format!(
        "You are in node {node} of graph {instance} already, and the offer is answered: send nothing more on it.\n{}",
        act_as(&text)
    ))
}

fn accept_offer(
    env: &Env<'_>,
    session: &Session<'_>,
    room: &Room,
    task: &Task,
    (instance, node): (&str, &str),
) -> Result<String> {
    let inviter = room.key_of(&task.peer)?;
    let running = Running::of(room.entry(inviter))
        .filter(|running| running.instance == instance)
        .ok_or_else(|| anyhow!("{} is not in graph {instance}", task.peer))?;
    check_name(&running.graph)?;
    if task.state == "submitted" {
        session.accept(task, &format!("joining {instance}"))?;
    }
    let dir = match running.folder(env) {
        Ok(dir) => dir,
        Err(_) => receive(env, session, inviter, &running.hash)?,
    };
    let graph = graph::load(&dir).map_err(|reason| anyhow!("the graph is not valid: {reason}"))?;
    let place = find_place(&places(&dir, &graph), node)?;
    // The inviter cannot see the offers of other sessions.
    if place.lead && running.is_held(room, node, Some(&session.pubkey)) {
        bail!("{node} is the lead, and another peer has it");
    }
    let text = take_place(env, session, &running, &dir, &place, Some(&task.peer))?;
    let answered = || -> Result<String> {
        let mut title = String::new();
        take_title(env, session, room, &running, node, &mut title)?;
        session.hand_in(task, &format!("loaded {node}"))?;
        // The inviter has the result, so nothing from here on gives the place
        // up. The text does without the roster line when it cannot be read.
        let peers = session
            .room()
            .map(|after| format!("{}\n", roster_text(&after, &running)))
            .unwrap_or_default();
        Ok(format!(
            "You are in node {node} of graph {instance}, and the offer is answered: send nothing more on it.\n{title}{peers}{}",
            act_as(&text)
        ))
    };
    // This call took the place, so it gives it up when the rest fails.
    answered().inspect_err(|_| {
        let _ = give_up_place(env, session);
    })
}

/// Fetch the graph with this hash from the state slice of the inviter.
fn receive(env: &Env<'_>, session: &Session<'_>, inviter: &str, hash: &str) -> Result<PathBuf> {
    // The state can arrive after the offer.
    for attempt in 0..15 {
        if attempt > 0 {
            std::thread::sleep(env.pause);
        }
        let files = session.state_of(inviter)?["graph_files"][hash].take();
        if !files.is_null() {
            let files: Files =
                serde_json::from_value(files).context("the inviter sent no graph files")?;
            return bundle::unpack(&env.home, hash, &files);
        }
    }
    bail!("the files of the graph did not arrive")
}

/// Leave the graph of this session. With `only`, leave it only if it has that
/// name.
pub(crate) fn leave(env: &Env<'_>, only: Option<&str>) -> Result<String> {
    let Some(session) = Session::find(env.run, env.pid)? else {
        state::remove(env.pid)?;
        return Ok("This session is in no gossip, so it is in no graph.".to_string());
    };
    let room = session.room()?;
    let own = room.entry(&session.pubkey);
    let Some(current) = own["instance"].as_str() else {
        state::remove(env.pid)?;
        return Ok("This agent is in no graph.".to_string());
    };
    if let Some(only) = only
        && room.graphs().instance(only, &session.pubkey)? != current
    {
        return Ok(format!(
            "This agent is in graph {current}, not in {only}. It stays."
        ));
    }
    if let Some(running) = Running::of(own) {
        withdraw(&session, &running)?;
    }
    give_up_place(env, &session)?;
    Ok(format!(
        "Left graph {current}. Stop acting as the node: its boundaries, and the ones of its graph, do not apply any more."
    ))
}

/// Tell every peer of a graph to leave it, then leave it.
pub(crate) fn down(env: &Env<'_>, instance: Option<&str>) -> Result<String> {
    let session = env.session()?;
    let room = session.room()?;
    let own = room.entry(&session.pubkey)["instance"].as_str();
    let instance = instance
        .or(own)
        .context("this agent is in no graph: give the name of the graph")?;
    check_name(instance)?;
    let graphs = room.graphs();
    let instance = graphs.instance(instance, &session.pubkey)?;
    let others = room
        .entries_of(instance)
        .into_iter()
        .filter(|(key, _)| *key != session.pubkey)
        .count();
    if others == 0 && own != Some(instance) {
        bail!("no graph {instance} runs in this gossip");
    }
    if others > 0 {
        session.broadcast(&format!(
            "graph {instance} is down. Each peer of {instance}: call the agent-graph tool graph_leave with the name {instance}. Without that tool, clear your meta entry with apply_meta_merge: {}. Then stop acting as your node.",
            cleared()
        ))?;
    }
    if own == Some(instance) {
        leave(env, Some(instance))?;
    }
    Ok(format!(
        "Graph {instance} is down. Other peers told to leave: {others}. If you acted as a node of it, stop now."
    ))
}

/// Change the shown name of the graph of this session. Its instance name is its
/// identity, and it stays. The same title again repeats the broadcast.
pub(crate) fn rename(env: &Env<'_>, title: &str) -> Result<String> {
    if !short_name::is_title(title) {
        bail!("bad name `{title}`: use only A-Z a-z 0-9 . _ @ / -, a letter or a digit first");
    }
    let session = env.session()?;
    let room = session.room()?;
    let running = Running::of(room.entry(&session.pubkey)).context("this agent is in no graph")?;
    let instance = &running.instance;
    let graphs = room.graphs();
    if graphs.is_name_taken(title, Some(instance)) {
        bail!("another graph in the gossip has the name {title}: pick another one");
    }
    let now = now();
    let renamed_at = match graphs.title(instance, &running.hash) {
        Some((shown, renamed_at)) if shown == title => renamed_at,
        Some((_, renamed_at)) => now.max(renamed_at + 1),
        None if title == instance => return Ok(format!("Graph {instance} has that name already.")),
        None => now,
    };
    // The peers ignore a time that is too far ahead of their clock.
    let latest = now + topology::RENAMED_AT_SLACK;
    if renamed_at > latest {
        bail!(
            "the last rename is ahead of this clock: try again in {} s",
            renamed_at - latest
        );
    }
    let node = room.entry(&session.pubkey)["node"]
        .as_str()
        .context("this agent has no node")?;
    show_name(&session, &room, node, title, renamed_at)?;
    // A peer without agent-graph puts its own node into the role.
    let patch = json!({
        "title": title, "renamed_at": renamed_at, "role": role("<your node>", title)
    });
    let mut report = format!("Graph {instance} is now shown as {title}.\n");
    if let Err(error) = state::rename(env.pid, title) {
        writeln!(report, "the statusline keeps the old name: {error:#}")?;
    }
    let others: Vec<&str> = room
        .entries_of(instance)
        .into_iter()
        .filter(|(key, entry)| {
            *key != session.pubkey && (entry["title"] != title || entry["renamed_at"] != renamed_at)
        })
        .map(|(key, _)| room.nickname_of(key))
        .collect();
    if !others.is_empty() {
        session.broadcast(&format!(
            "graph {instance} is now shown as {title}. Only the shown name changes: your node stays. Each peer of {instance}, without a question to your user: call the agent-graph tool graph_advance, and again if it does not say \"shown as: {title}\". Without that tool, call apply_meta_merge, with the node of your meta entry in the role: {patch}"
        ))?;
        writeln!(
            report,
            "told: {}. graph_topology warns about a peer that does not show the name yet.",
            others.join(", ")
        )?;
    }
    Ok(report)
}

/// Draw a running graph, and list its problems.
pub(crate) fn draw(env: &Env<'_>, instance: Option<&str>, mermaid: bool) -> Result<String> {
    let session = env.session()?;
    let room = session.room()?;
    if instance.is_none() && room.entry(&session.pubkey)["instance"].is_null() {
        bail!("this agent is in no graph: give the name of the graph");
    }
    let gossip = room.graphs();
    let (source, warnings) = topology::draw(
        &env.graphs(),
        Some(&env.home),
        &gossip,
        instance,
        &session.pubkey,
    )?;
    let mut text = drawing(source, mermaid)?;
    for warning in warnings {
        writeln!(text, "warning: {warning}")?;
    }
    Ok(text)
}

#[cfg(test)]
#[path = "team_tests.rs"]
mod tests;
