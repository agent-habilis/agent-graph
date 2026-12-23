use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::path::{Component, Path, PathBuf};
use std::sync::LazyLock;
use std::{fs, io};

use regex::Regex;
use sha2::{Digest, Sha256};

use crate::{frontmatter, markdown, node};

/// The class that marks the lead node of a graph. Any other class is only
/// style.
const LEAD: &str = "lead";

/// A vertex in the mermaid block: a node, or an external party.
#[derive(Debug)]
pub struct Vertex {
    pub id: String,
    /// The label, which names a folder in `<graph>/nodes/`.
    pub label: String,
    pub lead: bool,
    /// The subgraph that holds the node. `None` for an external party.
    pub subgraph: Option<String>,
    line: usize,
}

#[derive(Debug)]
pub struct Edge {
    pub name: Option<String>,
    pub from: String,
    pub to: String,
    /// `-->`, `<-->`, or `---`.
    pub arrow: String,
    /// The `|label|` text, without quotes.
    pub label: Option<String>,
    line: usize,
}

#[derive(Debug)]
pub struct Graph {
    pub description: String,
    pub scope: String,
    pub title: Option<String>,
    pub icon: Option<String>,
    pub vertices: Vec<Vertex>,
    pub edges: Vec<Edge>,
    content: String,
    /// Problems found while reading, as (line, reason). `lint` reports them.
    problems: Vec<(usize, String)>,
}

static EDGE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^([A-Za-z_][\w-]*)\s+(?:([a-z0-9-]+)@)?(<-->|-->|---)\s*(?:\|([^|]*)\|)?\s*([A-Za-z_][\w-]*)$")
        .expect("valid regex")
});
static VERTEX: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^([A-Za-z_][\w-]*)([\[({>].*[\])}])?(?::::(\w+))?$").expect("valid regex")
});

/// Read `<dir>/index.md` of a graph. Frontmatter errors fail the
/// load; mermaid problems are kept for `lint`, so that `nodes` can still read
/// a graph with a missing edge section.
///
/// # Errors
///
/// Fails when `index.md` cannot be read or its frontmatter is not valid.
pub fn load(dir: &Path) -> Result<Graph, String> {
    let content =
        fs::read_to_string(dir.join("index.md")).map_err(|err| format!("index.md: {err}"))?;
    let frontmatter =
        frontmatter::parse(&content).ok_or("index.md has no frontmatter with a `type:` key")?;
    match frontmatter.get("type") {
        Some("Graph") => {}
        other => {
            return Err(format!(
                "type is `{}`, must be `Graph`",
                other.unwrap_or("")
            ));
        }
    }
    let description = frontmatter
        .get("description")
        .filter(|description| !description.is_empty())
        .ok_or("no description")?
        .to_string();
    let scope = frontmatter.get("scope").unwrap_or("").to_string();
    if !matches!(scope.as_str(), "project" | "branch") {
        return Err(format!("scope is `{scope}`, must be `project` or `branch`"));
    }
    let title = frontmatter.get("title").map(str::to_string);
    let icon = frontmatter.get("icon").map(str::to_string);
    let mut graph = Graph {
        description,
        scope,
        title,
        icon,
        vertices: Vec::new(),
        edges: Vec::new(),
        content: String::new(),
        problems: Vec::new(),
    };
    parse_mermaid(&content, &mut graph);
    graph.content = content;
    Ok(graph)
}

fn parse_mermaid(content: &str, graph: &mut Graph) {
    let mut fences = Vec::new();
    let mut in_fence = false;
    for (index, line) in content.lines().enumerate() {
        if markdown::is_fence(line) {
            if !in_fence && line.trim() == "```mermaid" {
                fences.push(index + 1);
            }
            in_fence = !in_fence;
        }
    }
    let Some(&start) = fences.first() else {
        graph.problems.push((1, "no ```mermaid block".to_string()));
        return;
    };
    if fences.len() > 1 {
        graph
            .problems
            .push((fences[1], "more than one ```mermaid block".to_string()));
    }
    let mut subgraph: Option<String> = None;
    let mut header = false;
    let mut leads: Vec<String> = Vec::new();
    for (index, raw) in content.lines().enumerate().skip(start) {
        let number = index + 1;
        let line = raw.trim();
        if markdown::is_fence(line) {
            break;
        }
        if line.is_empty() || line.starts_with("%%") || line.starts_with("classDef ") {
            continue;
        }
        if !header {
            header = true;
            if line.starts_with("flowchart ") || line.starts_with("graph ") {
                continue;
            }
        }
        if let Some(rest) = line.strip_prefix("subgraph ") {
            let id = rest
                .split(|char: char| char.is_whitespace() || char == '[')
                .next()
                .unwrap_or("");
            subgraph = Some(id.to_string());
        } else if line == "end" {
            subgraph = None;
        } else if let Some(rest) = line.strip_prefix("class ") {
            let mut parts = rest.split_whitespace();
            let (Some(ids), Some(name)) = (parts.next(), parts.next()) else {
                graph
                    .problems
                    .push((number, format!("unknown line `{line}`")));
                continue;
            };
            if name == LEAD {
                leads.extend(ids.split(',').map(str::to_string));
            }
        } else if let Some(caps) = EDGE.captures(line) {
            graph.edges.push(Edge {
                name: caps.get(2).map(|name| name.as_str().to_string()),
                from: caps[1].to_string(),
                to: caps[5].to_string(),
                arrow: caps[3].to_string(),
                label: caps
                    .get(4)
                    .map(|label| label.as_str().trim().trim_matches('"').to_string())
                    .filter(|label| !label.is_empty()),
                line: number,
            });
        } else if let Some(caps) = VERTEX.captures(line) {
            let id = caps[1].to_string();
            let label = caps.get(2).map_or(id.clone(), |shape| {
                shape
                    .as_str()
                    .trim_matches(|char: char| "[](){}>\"".contains(char))
                    .to_string()
            });
            graph.vertices.push(Vertex {
                id,
                label,
                lead: caps.get(3).is_some_and(|class| class.as_str() == LEAD),
                subgraph: subgraph.clone(),
                line: number,
            });
        } else {
            graph
                .problems
                .push((number, format!("unknown line `{line}`")));
        }
    }
    for id in leads {
        if let Some(vertex) = graph.vertices.iter_mut().find(|vertex| vertex.id == id) {
            vertex.lead = true;
        }
    }
}

/// The SHA-256 of the graph folder at `dir`, as hex: the id of the
/// graph between peers. It covers the relative path and the content of each file
/// of `files`, in path order, and no timestamps, so a copy of the folder has the
/// same hash.
///
/// # Errors
///
/// Fails when a file in `dir` cannot be read.
pub fn hash(dir: &Path) -> io::Result<String> {
    let mut files = files(dir)?;
    files.sort();
    let mut hasher = Sha256::new();
    for file in files {
        let content = fs::read(&file)?;
        let relative = file.strip_prefix(dir).unwrap_or(&file);
        hasher.update(relative.to_string_lossy().as_bytes());
        hasher.update(b"\0");
        hasher.update((content.len() as u64).to_le_bytes());
        hasher.update(&content);
    }
    let mut hex = String::with_capacity(64);
    for byte in hasher.finalize() {
        let _ = write!(hex, "{byte:02x}");
    }
    Ok(hex)
}

/// The files of the graph folder at `dir`, in no order. The `.DS_Store` files
/// that macOS adds are not part of a graph.
///
/// # Errors
///
/// Fails when a folder in `dir` cannot be read.
pub fn files(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    collect_files(dir, &mut files)?;
    Ok(files)
}

fn collect_files(dir: &Path, files: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            collect_files(&path, files)?;
        } else if path.file_name().is_none_or(|name| name != ".DS_Store") {
            files.push(path);
        }
    }
    Ok(())
}

/// An error for each file that is not text: a graph goes to other peers as
/// text.
fn file_errors(dir: &Path) -> Vec<(usize, String)> {
    let files = match files(dir) {
        Ok(files) => files,
        Err(error) => return vec![(1, format!("cannot read the graph folder: {error}"))],
    };
    files
        .iter()
        .filter_map(|file| {
            let name = file.strip_prefix(dir).unwrap_or(file).display();
            let reason = match fs::read(file) {
                Ok(content) if str::from_utf8(&content).is_ok() => return None,
                Ok(_) => format!("`{name}` is not a text file"),
                Err(error) => format!("cannot read `{name}`: {error}"),
            };
            Some((1, reason))
        })
        .collect()
}

/// Whether `name` can be the id or the folder of a node. It goes into the
/// label of an offer and into the folders of a peer, so it has few characters,
/// and it stays in `nodes/`: no `..` and no leading `/`.
#[must_use]
pub fn is_node_name(name: &str) -> bool {
    let characters = name
        .chars()
        .all(|char| char.is_ascii_alphanumeric() || "._@/-".contains(char));
    let inside = Path::new(name)
        .components()
        .all(|part| matches!(part, Component::Normal(_)));
    !name.is_empty() && characters && inside
}

/// An error for each node id, node label, and folder under `nodes/` that is
/// not a node name, as (line, reason). `files` are the paths of the files in
/// the graph folder. A party outside a subgraph is not a node, and its label is
/// free.
#[must_use]
pub fn name_errors<'files>(
    graph: &Graph,
    files: impl IntoIterator<Item = &'files Path>,
) -> Vec<(usize, String)> {
    let vertices = graph
        .vertices
        .iter()
        .filter(|vertex| vertex.subgraph.is_some())
        .flat_map(|vertex| [&vertex.id, &vertex.label].map(|name| (vertex.line, name.as_str())));
    let folders = files.into_iter().filter_map(|file| {
        let mut parts = file.strip_prefix("nodes").ok()?.components();
        let folder = parts.next()?.as_os_str().to_str()?;
        // A file in `nodes/` itself is in no folder.
        parts.next().map(|_| (1, folder))
    });
    vertices
        .chain(folders)
        .filter(|(_, name)| !is_node_name(name))
        .map(|(line, name)| {
            let reason = format!("{name:?} is not a node name: use A-Z a-z 0-9 . _ @ / -");
            (line, reason)
        })
        .collect()
}

/// The node folder of a vertex in the graph at `dir`.
#[must_use]
pub fn node_dir(dir: &Path, vertex: &Vertex) -> PathBuf {
    dir.join("nodes").join(&vertex.label)
}

/// Check the graph against the lint rules. Each error is (line,
/// reason).
#[must_use]
pub fn lint(dir: &Path, graph: &Graph) -> Vec<(usize, String)> {
    let mut errors = graph.problems.clone();
    let by_id: HashMap<&str, &Vertex> = graph
        .vertices
        .iter()
        .map(|vertex| (vertex.id.as_str(), vertex))
        .collect();

    errors.extend(node_errors(dir, graph));
    errors.extend(control_errors(graph));
    errors.extend(file_errors(dir));
    // `file_errors` reports a folder that cannot be read.
    let files = files(dir).unwrap_or_default();
    let relative = files.iter().filter_map(|file| file.strip_prefix(dir).ok());
    errors.extend(name_errors(graph, relative));

    let mut names: Vec<&str> = Vec::new();
    for edge in &graph.edges {
        let ends = [edge.from.as_str(), edge.to.as_str()];
        let Some(from) = by_id.get(ends[0]) else {
            errors.push((edge.line, format!("edge to unknown node `{}`", ends[0])));
            continue;
        };
        let Some(to) = by_id.get(ends[1]) else {
            errors.push((edge.line, format!("edge to unknown node `{}`", ends[1])));
            continue;
        };
        if from.subgraph != to.subgraph {
            for node in [from, to] {
                if node.subgraph.is_some() && !node.lead {
                    errors.push((
                        edge.line,
                        format!(
                            "edge crosses the subgraph boundary at node `{}`, which is not the lead",
                            node.id
                        ),
                    ));
                }
            }
        }
        match &edge.name {
            None => errors.push((edge.line, "edge has no name".to_string())),
            Some(name) if names.contains(&name.as_str()) => errors.push((
                edge.line,
                format!("edge name `{name}` is used more than once"),
            )),
            Some(name) => names.push(name),
        }
    }

    let sections = edge_sections(&graph.content);
    for edge in &graph.edges {
        if let Some(name) = &edge.name
            && !sections.iter().any(|(_, section, _)| section == name)
        {
            errors.push((
                edge.line,
                format!("edge `{name}` has no `### {name}` section"),
            ));
        }
    }
    for (line, name, has_text) in &sections {
        if !names.contains(&name.as_str()) {
            errors.push((*line, format!("section `{name}` names no edge")));
        } else if !has_text {
            errors.push((*line, format!("section `{name}` is empty")));
        }
    }

    if let Err(error) = markdown::check_boundaries(&graph.content) {
        errors.push(error);
    }
    // A reason can quote the graph, and it goes to a terminal.
    for (_, reason) in &mut errors {
        if reason.contains(char::is_control) {
            *reason = reason.escape_debug().to_string();
        }
    }
    errors.sort();
    errors.dedup();
    errors
}

/// An error for each title, icon, or node label of the graph that has a
/// control character, as (line, reason). These texts reach the statusline of
/// each peer, where an escape sequence would act on the terminal. `node::load`
/// does the same for the icon of a node.
#[must_use]
pub fn control_errors(graph: &Graph) -> Vec<(usize, String)> {
    let fields = [("title", &graph.title), ("icon", &graph.icon)]
        .into_iter()
        .filter_map(|(key, value)| Some((1, key.to_string(), value.as_deref()?)));
    let labels = graph.vertices.iter().map(|vertex| {
        let what = format!("label of `{}`", vertex.id);
        (vertex.line, what, vertex.label.as_str())
    });
    fields
        .chain(labels)
        .filter(|(_, _, text)| text.contains(char::is_control))
        .map(|(line, what, _)| (line, format!("the {what} has a control character")))
        .collect()
}

/// An error for each node folder that is missing or not valid, and for each
/// subgraph that does not have exactly one lead.
fn node_errors(dir: &Path, graph: &Graph) -> Vec<(usize, String)> {
    let mut errors = Vec::new();
    let mut leads: BTreeMap<&str, Vec<&Vertex>> = BTreeMap::new();
    for node in graph.vertices.iter().filter(|node| node.subgraph.is_some()) {
        let subgraph = node.subgraph.as_deref().unwrap_or("");
        let entry = leads.entry(subgraph).or_default();
        if node.lead {
            entry.push(node);
        }
        let folder = node_dir(dir, node);
        if folder.is_dir() {
            match node::load(&folder) {
                Err(reason) => errors.push((
                    node.line,
                    format!("node `{}` is not valid: {reason}", node.label),
                )),
                Ok(loaded) if node.lead && loaded.count != node::Count::Exact(1) => errors.push((
                    node.line,
                    format!(
                        "lead node `{}` has count {}, must be 1: the lead is the one peer that talks to the user",
                        node.label, loaded.count
                    ),
                )),
                Ok(_) => {}
            }
        } else {
            errors.push((node.line, format!("node `{}` not found", node.label)));
        }
    }
    for (subgraph, nodes) in &leads {
        let line = graph
            .vertices
            .iter()
            .find(|node| node.subgraph.as_deref() == Some(subgraph))
            .map_or(1, |node| node.line);
        match nodes.len() {
            0 => errors.push((line, format!("subgraph `{subgraph}` has no lead"))),
            1 => {}
            _ => errors.push((
                nodes[1].line,
                format!("subgraph `{subgraph}` has more than one lead"),
            )),
        }
    }
    errors
}

/// The `### <name>` sections under `## Edges`, as (line, name, has text).
fn edge_sections(content: &str) -> Vec<(usize, String, bool)> {
    let Some(section) = markdown::section(content, "## Edges") else {
        return Vec::new();
    };
    let mut sections: Vec<(usize, String, bool)> = Vec::new();
    for (number, line) in section.lines {
        if let Some(name) = line.strip_prefix("### ") {
            sections.push((number, name.trim().to_string(), false));
        } else if !line.trim().is_empty()
            && let Some(last) = sections.last_mut()
        {
            last.2 = true;
        }
    }
    sections
}
