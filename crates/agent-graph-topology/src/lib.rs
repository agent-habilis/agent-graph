#![feature(coroutines)]

mod gallery;
mod mascot;
mod names;
mod screen;
mod tree;

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use agent_graph_core::graph::{self, Graph};
use agent_graph_core::name;
use agent_graph_core::node::{self, Count};
use anyhow::{Context, Result, anyhow, bail};
pub use gallery::show_mascots;
pub use mascot::{Role, VARIATIONS};
pub use screen::show;
use serde_json::Value;

/// The gossip documents, as printed by `agent-gossip meta get` and `peers`.
#[derive(Debug)]
pub struct Gossip {
    meta: Value,
    roster: Value,
}

impl Gossip {
    /// Read the meta and roster JSON files.
    ///
    /// # Errors
    ///
    /// Fails when a file cannot be read or parsed, or holds an
    /// `agent-gossip` error.
    pub fn read(meta: &Path, roster: &Path) -> Result<Self> {
        let read = |path: &Path| -> Result<Value> {
            let text =
                fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
            let value: Value =
                serde_json::from_str(&text).with_context(|| format!("parse {}", path.display()))?;
            if value["ok"] == false {
                bail!(
                    "{}: agent-gossip failed: {}",
                    path.display(),
                    value["error"]
                );
            }
            Ok(value)
        };
        Ok(Self::new(read(meta)?, read(roster)?))
    }

    /// The documents as values: the output of `meta get` and of `peers`.
    #[must_use]
    pub fn new(meta: Value, roster: Value) -> Self {
        let mut gossip = Self { meta, roster };
        gossip.name_entries_from_roster();
        gossip
    }

    /// Set the nickname of each entry to the one of the roster row with its
    /// key. The entry holds only what the peer says about itself, and a peer
    /// that joined without the MCP join tools says nothing. The roster has no
    /// row for this agent, so its own entry stays as it is.
    fn name_entries_from_roster(&mut self) {
        let rows = self.roster["peers"].as_array().into_iter().flatten();
        for row in rows {
            let (Some(key), Some(nickname)) = (row["pubkey"].as_str(), row["nickname"].as_str())
            else {
                continue;
            };
            if let Some(entry) = self.meta["document"]
                .get_mut(key)
                .and_then(Value::as_object_mut)
            {
                entry.insert("nickname".to_string(), nickname.into());
            }
        }
    }

    fn entry(&self, key: &str) -> &Value {
        &self.meta["document"][key]
    }

    /// The meta entries of the peers that did not leave or die, with their
    /// session keys.
    fn live_entries(&self) -> impl Iterator<Item = (&str, &Value)> {
        let absent: Vec<&str> = self.meta["absent"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        self.meta["document"]
            .as_object()
            .into_iter()
            .flatten()
            .map(|(key, entry)| (key.as_str(), entry))
            .filter(move |(key, _)| !absent.contains(key))
    }

    /// The instance that `name` means: the instance of that name, else the one
    /// instance with that title. The title is the one that `draw` shows to
    /// `me`, so it comes from the same hash.
    ///
    /// # Errors
    ///
    /// Fails if two or more instances have that title.
    pub fn instance<'a>(&'a self, name: &'a str, me: &str) -> Result<&'a str> {
        let instances: BTreeSet<&str> = self
            .live_entries()
            .filter_map(|(_, entry)| entry["instance"].as_str())
            .collect();
        if instances.contains(name) {
            return Ok(name);
        }
        let titled: Vec<&str> = instances
            .into_iter()
            .filter(|instance| {
                let entries = self.graph_entries(instance);
                // With no one hash, look at all, so `draw` can say why.
                let hash = graph_hash(&entries, me, instance).ok();
                title(&entries, hash).is_some_and(|(title, _)| title == name)
            })
            .collect();
        match titled.as_slice() {
            [] => Ok(name),
            [instance] => Ok(instance),
            _ => bail!(
                "`{name}` is the title of {} graphs: {} · give the instance",
                titled.len(),
                titled.join(", ")
            ),
        }
    }

    /// The title of `instance` and its `renamed_at`, if a peer renamed it.
    #[must_use]
    pub fn title(&self, instance: &str, hash: &str) -> Option<(&str, u64)> {
        title(&self.graph_entries(instance), Some(hash))
    }

    /// Whether a live graph other than `except` has `name` as its instance name
    /// or as a title.
    #[must_use]
    pub fn is_name_taken(&self, name: &str, except: Option<&str>) -> bool {
        self.live_entries().any(|(_, entry)| {
            entry["instance"]
                .as_str()
                .is_some_and(|instance| Some(instance) != except)
                && (entry["instance"] == name || entry["title"] == name)
        })
    }

    /// The meta entries of the graph, each with its session key: each live
    /// peer whose `instance` is `instance`, sorted by nickname. A peer in
    /// `absent` left or died, so its entry is history.
    fn graph_entries(&self, instance: &str) -> Vec<(&str, &Value)> {
        let mut entries: Vec<(&str, &Value)> = self
            .live_entries()
            .filter(|(_, entry)| entry["instance"] == instance)
            .collect();
        entries.sort_by_key(|&(key, entry)| (nick(key, entry), key));
        entries
    }

    fn roster_peer(&self, key: &str) -> Option<&Value> {
        self.roster["peers"]
            .as_array()?
            .iter()
            .find(|peer| peer["pubkey"] == key)
    }
}

/// The nickname of a meta entry, or the start of its key when nothing names
/// it. Two peers can share a nickname, so never join an entry by it.
fn nick<'a>(key: &'a str, entry: &'a Value) -> &'a str {
    entry["nickname"]
        .as_str()
        .unwrap_or_else(|| key.get(..8).unwrap_or(key))
}

/// How far in the future a `renamed_at` can be, for clocks that differ. A
/// larger value would keep every later rename from winning.
pub const RENAMED_AT_SLACK: u64 = 86_400;

/// The title of a graph: the title of its peer with the last `renamed_at`,
/// then the title that sorts first. Only a peer counts, with a node and
/// `hash`, so that a left-over entry cannot rename a graph. A title with other
/// characters, or without a good `renamed_at`, is not one.
fn title<'a>(entries: &[(&str, &'a Value)], hash: Option<&str>) -> Option<(&'a str, u64)> {
    let latest = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
        .saturating_add(RENAMED_AT_SLACK);
    entries
        .iter()
        .filter(|(_, entry)| {
            entry["node"].is_string() && hash.is_none_or(|hash| entry["hash"] == hash)
        })
        .filter_map(|(_, entry)| {
            let title = entry["title"]
                .as_str()
                .filter(|title| name::is_title(title))?;
            let renamed_at = entry["renamed_at"].as_u64().filter(|at| *at <= latest)?;
            Some((renamed_at, Reverse(title)))
        })
        .max()
        .map(|(renamed_at, Reverse(title))| (title, renamed_at))
}

/// The peers of each node, each with its session key and its meta entry.
type Placed<'a> = BTreeMap<&'a str, Vec<(&'a str, &'a Value)>>;

/// Draw the graph `instance`, or the graph of `me`, as a Mermaid flowchart.
/// `me` is the session key of this agent. `home` holds the received graphs.
/// Also return one warning per problem, sorted.
///
/// # Errors
///
/// Fails when the graph has no peers, its hash is not clear, or no local
/// graph has that hash.
pub fn draw(
    graphs: &BTreeMap<String, PathBuf>,
    home: Option<&Path>,
    gossip: &Gossip,
    instance: Option<&str>,
    me: &str,
) -> Result<(String, Vec<String>)> {
    let instance = match instance {
        Some(name) => gossip.instance(name, me)?,
        None if gossip.entry(me).is_null() => bail!("`{me}` is not in the gossip meta"),
        None => gossip.entry(me)["instance"]
            .as_str()
            .ok_or_else(|| anyhow!("`{me}` is not in a graph"))?,
    };
    let entries = gossip.graph_entries(instance);
    if entries.is_empty() {
        bail!("graph `{instance}` has no peers");
    }
    let hash = graph_hash(&entries, me, instance)?;
    let name = entries
        .iter()
        .find(|(_, entry)| entry["hash"] == hash)
        .and_then(|(_, entry)| entry["graph"].as_str());
    let dir = find_graph(graphs, home, name, hash)?;
    let graph =
        graph::load(&dir).map_err(|reason| anyhow!("graph {hash} is not valid: {reason}"))?;
    Ok(render(&dir, &graph, gossip, instance, hash, &entries, me))
}

/// The hash of the running graph: the hash of `me` if `me` is in the graph,
/// else the one hash that its entries share. Two graphs with one name are an
/// error.
fn graph_hash<'a>(entries: &[(&str, &'a Value)], me: &str, instance: &str) -> Result<&'a str> {
    if let Some(hash) = entries
        .iter()
        .find(|(key, _)| *key == me)
        .and_then(|(_, entry)| entry["hash"].as_str())
    {
        return Ok(hash);
    }
    let mut hashes: Vec<&str> = entries
        .iter()
        .filter_map(|(_, entry)| entry["hash"].as_str())
        .collect();
    hashes.sort_unstable();
    hashes.dedup();
    match hashes.as_slice() {
        [hash] => Ok(hash),
        [] => bail!("graph `{instance}` has no hash in the gossip meta"),
        _ => bail!(
            "graph `{instance}` has {} hashes: {}",
            hashes.len(),
            hashes
                .iter()
                .map(|hash| hash_prefix(hash))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

/// The graph folder with this hash: a graph that the cwd sees, else a
/// graph that a peer received in `<home>/.agent-graph/graphs/<hash>`.
///
/// # Errors
///
/// Fails when no graph has this hash. `name` is only for the message.
pub fn find_graph(
    graphs: &BTreeMap<String, PathBuf>,
    home: Option<&Path>,
    name: Option<&str>,
    hash: &str,
) -> Result<PathBuf> {
    let received = home.map(|home| home.join(".agent-graph/graphs").join(hash));
    if let Some(dir) = graphs
        .values()
        .chain(&received)
        .find(|dir| graph::hash(dir).is_ok_and(|found| found == hash))
    {
        return Ok(dir.clone());
    }
    match name.and_then(|name| Some((name, graph::hash(graphs.get(name)?)))) {
        Some((name, Ok(found))) => bail!(
            "graph `{name}` has changed since the instance started: its hash is {}, the instance has {}",
            hash_prefix(&found),
            hash_prefix(hash)
        ),
        _ => bail!("graph {hash} not found"),
    }
}

fn render(
    dir: &Path,
    graph: &Graph,
    gossip: &Gossip,
    instance: &str,
    hash: &str,
    entries: &[(&str, &Value)],
    me: &str,
) -> (String, Vec<String>) {
    let title = title(entries, Some(hash)).map(|(title, _)| title);
    let shown = title.unwrap_or(instance);
    let mut warnings = entry_problems(shown, hash, entries);
    let peers: Vec<(&str, &Value)> = entries
        .iter()
        .filter(|(_, entry)| {
            entry["hash"] == hash && entry["graph"].is_string() && entry["node"].is_string()
        })
        .copied()
        .collect();
    let mut placed: Placed<'_> = BTreeMap::new();
    for &(key, entry) in &peers {
        let node = entry["node"].as_str().unwrap_or_default();
        placed.entry(node).or_default().push((key, entry));
    }
    warnings.extend(unknown_nodes(graph, &placed));
    let mut vertices = String::new();
    let mut ids: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    let mut drawn = 0;
    for vertex in &graph.vertices {
        if vertex.subgraph.is_none() {
            ids.insert(&vertex.id, vec![mermaid_id(&vertex.id)]);
            continue;
        }
        let node = node::load(&graph::node_dir(dir, vertex))
            .map_err(|reason| warnings.push(format!("{} · not valid: {reason}", vertex.label)))
            .ok();
        let count = node.as_ref().map(|node| node.count);
        let preferred = node.and_then(|node| node.model);
        let members = placed.get(vertex.id.as_str()).cloned().unwrap_or_default();
        drawn += members.len();
        warnings.extend(untitled(title, &members));
        warnings.extend(open_places(&vertex.label, count, members.len()));
        let (open_shape, close_shape) = if vertex.lead {
            if members.len() > 1 {
                warnings.push(format!(
                    "{} · {} peers in the lead node",
                    vertex.label,
                    members.len()
                ));
            }
            ('(', ')')
        } else {
            ('[', ']')
        };
        let mut peer_ids = Vec::new();
        // A `*` node with no peers stays in the drawing, so that its edges do.
        if count == Some(Count::Any) && members.is_empty() {
            let id = format!("{}__{}__none", mermaid_id(instance), mermaid_id(&vertex.id));
            let label = clean(&format!("{} · no peers", vertex.label));
            let _ = writeln!(vertices, "    {id}{open_shape}{label}{close_shape}");
            peer_ids.push(id);
        }
        for (key, meta) in members {
            let nick = nick(key, meta);
            let mut problems = problems(gossip, key, meta, preferred.as_deref(), me);
            if let Some(inviter) = meta["invited_by"].as_str()
                && !peers
                    .iter()
                    .any(|&(peer, entry)| self::nick(peer, entry) == inviter)
            {
                problems.push(format!("invited_by {inviter} is not a peer"));
            }
            let label = label(&vertex.label, nick, meta, key == me, !problems.is_empty());
            warnings.extend(
                problems
                    .into_iter()
                    .map(|problem| format!("{} · {nick} · {problem}", vertex.label)),
            );
            let id = format!(
                "{}__{}__{}",
                mermaid_id(instance),
                mermaid_id(&vertex.id),
                mermaid_id(key.get(..8).unwrap_or(key))
            );
            let _ = writeln!(
                vertices,
                "    {id}{open_shape}{}{close_shape}",
                clean(&label)
            );
            peer_ids.push(id);
        }
        ids.insert(&vertex.id, peer_ids);
    }

    let heading = match title.filter(|title| *title != instance) {
        Some(title) => format!("{title} · {instance}"),
        None => instance.to_string(),
    };
    let mut out = header(graph, &heading, hash, drawn);
    out += &vertices;
    out += "  end\n";
    out += &edges(graph, &ids);
    let mut warnings: Vec<String> = warnings.iter().map(|warning| one_line(warning)).collect();
    warnings.sort();
    (out, warnings)
}

/// A warning for each peer of a node that does not show the title of the graph.
fn untitled(title: Option<&str>, members: &[(&str, &Value)]) -> Vec<String> {
    let Some(title) = title else {
        return Vec::new();
    };
    members
        .iter()
        .filter(|(_, meta)| meta["title"] != title)
        .map(|&(key, meta)| format!("{title} · {} · does not show the title", nick(key, meta)))
        .collect()
}

/// A warning for a node with a fixed count that is not full. A `*` node has no
/// places to fill, and a node that is not valid has no known count.
fn open_places(node: &str, count: Option<Count>, filled: usize) -> Option<String> {
    let Some(Count::Exact(count)) = count else {
        return None;
    };
    let open = usize::try_from(count)
        .unwrap_or(usize::MAX)
        .checked_sub(filled)
        .filter(|open| *open > 0)?;
    let noun = if open == 1 { "place" } else { "places" };
    Some(format!("{node} · {open} open {noun}"))
}

/// A warning for entries with another hash, for each entry that misses a key,
/// and for more than one founder: an entry without `invited_by` started the
/// graph.
fn entry_problems(instance: &str, hash: &str, entries: &[(&str, &Value)]) -> Vec<String> {
    let mut warnings = Vec::new();
    let other: Vec<&str> = entries
        .iter()
        .filter(|(_, entry)| entry["hash"].is_string() && entry["hash"] != hash)
        .map(|&(key, entry)| nick(key, entry))
        .collect();
    if !other.is_empty() {
        let peers = if other.len() == 1 { "peer" } else { "peers" };
        warnings.push(format!(
            "{instance} · {} {peers} with another hash · {}",
            other.len(),
            other.join(" ")
        ));
    }
    let same: Vec<&(&str, &Value)> = entries
        .iter()
        .filter(|(_, entry)| !entry["hash"].is_string() || entry["hash"] == hash)
        .collect();
    for &&(key, entry) in &same {
        if let Some(missing) = ["hash", "graph", "node"]
            .into_iter()
            .find(|field| !entry[*field].is_string())
        {
            let nick = nick(key, entry);
            warnings.push(format!("{instance} · {nick} · meta has no {missing}"));
        }
    }
    let founders: Vec<&str> = same
        .iter()
        .filter(|(_, entry)| entry["invited_by"].is_null())
        .map(|&&(key, entry)| nick(key, entry))
        .collect();
    if founders.len() > 1 {
        warnings.push(format!(
            "{instance} · {} founders · {}",
            founders.len(),
            founders.join(" ")
        ));
    }
    warnings
}

/// The first lines: the direction, the external vertices, and the graph box.
fn header(graph: &Graph, heading: &str, hash: &str, drawn: usize) -> String {
    let mut out = String::from("flowchart TD\n");
    for vertex in graph
        .vertices
        .iter()
        .filter(|vertex| vertex.subgraph.is_none())
    {
        let _ = writeln!(
            out,
            "  {}[{}]",
            mermaid_id(&vertex.id),
            clean(&vertex.label)
        );
    }
    let peers = if drawn == 1 { "peer" } else { "peers" };
    let _ = writeln!(
        out,
        "  subgraph \"{} · {drawn} {peers} · {}\"",
        clean(heading),
        hash_prefix(hash)
    );
    out
}

/// A warning for each peer in a node that the graph does not have.
fn unknown_nodes(graph: &Graph, placed: &Placed<'_>) -> Vec<String> {
    placed
        .iter()
        .filter(|(id, _)| {
            !graph
                .vertices
                .iter()
                .any(|vertex| vertex.subgraph.is_some() && vertex.id == **id)
        })
        .flat_map(|(id, members)| {
            members
                .iter()
                .map(move |&(key, entry)| format!("{id} · {} · not in the graph", nick(key, entry)))
        })
        .collect()
}

fn label(node: &str, nick: &str, meta: &Value, me: bool, warn: bool) -> String {
    let mut label = format!("{node} · {nick}");
    if me {
        label += " ← you";
    }
    for key in ["model", "status"] {
        if let Some(value) = meta[key].as_str() {
            let _ = write!(label, " · {value}");
        }
    }
    if warn {
        label += " ⚠";
    }
    label
}

fn problems(
    gossip: &Gossip,
    key: &str,
    meta: &Value,
    preferred: Option<&str>,
    me: &str,
) -> Vec<String> {
    let mut problems = Vec::new();
    if let (Some(preferred), Some(model)) = (preferred, meta["model"].as_str())
        && !model.to_lowercase().contains(&preferred.to_lowercase())
    {
        problems.push(format!("model {model} does not match {preferred}"));
    }
    // A peer without agent-graph cannot hash the graph folder. It joins
    // with the node context that the inviter sent, and says so.
    if meta["verified"] == false {
        problems.push("graph not verified".to_string());
    }
    match gossip.roster_peer(key) {
        Some(peer) if peer["quiet"] == true => problems.push("quiet".to_string()),
        None if key != me => problems.push("gone from the roster".to_string()),
        _ => {}
    }
    problems
}

/// Each edge of the graph, from every peer of one node to every
/// peer of the other.
fn edges(graph: &Graph, ids: &BTreeMap<&str, Vec<String>>) -> String {
    let mut out = String::new();
    for edge in &graph.edges {
        let (Some(from), Some(to)) = (ids.get(edge.from.as_str()), ids.get(edge.to.as_str()))
        else {
            continue;
        };
        // figurehead, the Mermaid renderer of `ahre`, does not parse `<-->`.
        let arrow = if edge.arrow == "<-->" {
            "---"
        } else {
            &edge.arrow
        };
        let label = edge
            .label
            .as_ref()
            .or(edge.name.as_ref())
            .map(|label| format!("|{}|", clean(label)))
            .unwrap_or_default();
        for from_id in from {
            for to_id in to {
                let _ = writeln!(out, "  {from_id} {arrow}{label} {to_id}");
            }
        }
    }
    out
}

/// A Mermaid id: each character that is not alphanumeric becomes `_`, so
/// that a `-` is not read as part of an arrow. The renderer drops a vertex whose
/// id starts with a digit, as the short hash of an instance can, so a letter
/// goes in front of it.
fn mermaid_id(text: &str) -> String {
    let letter = text.starts_with(|first: char| first.is_ascii_digit());
    letter
        .then_some('g')
        .into_iter()
        .chain(text.chars())
        .map(|char| {
            if char.is_ascii_alphanumeric() {
                char
            } else {
                '_'
            }
        })
        .collect()
}

/// One line: each control character, such as a line break, becomes a space.
fn one_line(text: &str) -> String {
    text.chars()
        .map(|char| if char.is_control() { ' ' } else { char })
        .collect()
}

/// A one-line label without the characters that end a Mermaid label.
fn clean(text: &str) -> String {
    one_line(text)
        .chars()
        .filter(|char| !"[](){}|\"".contains(*char))
        .collect()
}

fn hash_prefix(hash: &str) -> &str {
    hash.get(..6).unwrap_or(hash)
}

/// Draw Mermaid source as terminal text, with the vendored render.
///
/// # Errors
///
/// Fails when the source is not valid Mermaid.
pub fn render_mermaid(source: &str) -> Result<String> {
    agent_habilis_render::mermaid::mermaid(source)
}
