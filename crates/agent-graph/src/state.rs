use std::path::PathBuf;
use std::{fs, io};

use agent_graph_core::graph::Graph;
use agent_graph_core::node::Node;
use anyhow::{Context, Result, bail};
use serde_json::{Map, Value};

const DIR: &str = "/tmp/agent-graph";

/// Write `/tmp/agent-graph/<pid>.json`: the graph and node of the agent
/// with that pid, for the statusline. A standalone node has no graph, so the
/// file has no `graph` key. The `name` is the label of the agent: the running
/// graph for a node of a graph, or the node itself. The keys `graph` and `node` stay, because
/// agent-statusline reads them. The write is atomic, so a statusline
/// never reads half a file.
pub(crate) fn write(
    pid: u32,
    graph: Option<(&str, &Graph)>,
    node: (&str, &Node),
    label: Option<&str>,
) -> Result<()> {
    let mut state = Map::new();
    state.insert("pid".into(), pid.into());
    if let Some(label) = label {
        state.insert("name".into(), label.into());
        // A renamed graph keeps its title: `instance` holds the name that
        // `node-up` gets, and `name` the title that the statusline shows.
        if graph.is_some()
            && let Ok(Some(old)) = read(pid)
            && old.get("instance").and_then(Value::as_str) == Some(label)
            && let Some(title) = old.get("name")
        {
            state.insert("name".into(), title.clone());
            state.insert("instance".into(), label.into());
        }
    }
    if let Some((name, graph)) = graph {
        let title = graph.title.as_deref().unwrap_or(name);
        insert(&mut state, "graph", title, graph.icon.as_deref());
    }
    insert(&mut state, "node", node.0, node.1.icon.as_deref());
    store(pid, state)
}

/// Set the shown name of the graph in the state file of `pid`, and keep every
/// other key. A missing file is an error, so that the caller can say that the
/// statusline did not change.
pub(crate) fn rename(pid: u32, title: &str) -> Result<()> {
    let Some(mut state) = read(pid)? else {
        bail!("no state file for pid {pid}");
    };
    if !state.contains_key("graph") {
        bail!("pid {pid} has a standalone node, not a node of a graph");
    }
    if !state.contains_key("instance")
        && let Some(name) = state.get("name").cloned()
    {
        state.insert("instance".into(), name);
    }
    state.insert("name".into(), title.into());
    store(pid, state)
}

/// Whether the record of `pid` is of a node of a graph. A file that cannot be
/// read is not: the tools of a standalone node then replace or remove it.
pub(crate) fn is_in_graph(pid: u32) -> bool {
    matches!(read(pid), Ok(Some(state)) if state.contains_key("graph"))
}

/// The state file of `pid`, or `None` when there is none.
fn read(pid: u32) -> Result<Option<Map<String, Value>>> {
    let path = PathBuf::from(DIR).join(format!("{pid}.json"));
    let text = match fs::read_to_string(&path) {
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(None),
        text => text.with_context(|| format!("read {}", path.display()))?,
    };
    let state = serde_json::from_str(&text).with_context(|| format!("parse {}", path.display()))?;
    Ok(Some(state))
}

fn store(pid: u32, mut state: Map<String, Value>) -> Result<()> {
    state.sort_keys();
    let dir = PathBuf::from(DIR);
    fs::create_dir_all(&dir)?;
    let path = dir.join(format!("{pid}.json"));
    let tmp = dir.join(format!("{pid}.json.tmp"));
    fs::write(&tmp, format!("{}\n", Value::Object(state)))?;
    fs::rename(&tmp, &path)?;
    Ok(())
}

/// Remove `/tmp/agent-graph/<pid>.json`. A missing file is not an error: the
/// agent has no node either way.
pub(crate) fn remove(pid: u32) -> Result<()> {
    match fs::remove_file(PathBuf::from(DIR).join(format!("{pid}.json"))) {
        Err(err) if err.kind() != io::ErrorKind::NotFound => Err(err.into()),
        _ => Ok(()),
    }
}

fn insert(state: &mut Map<String, Value>, key: &str, name: &str, icon: Option<&str>) {
    state.insert(key.into(), name.into());
    if let Some(icon) = icon {
        state.insert(format!("{key}_icon"), icon.into());
    }
}
