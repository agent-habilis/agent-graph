use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use crate::{frontmatter, markdown};

#[derive(Debug)]
pub struct Node {
    pub description: String,
    pub tags: Vec<String>,
    pub icon: Option<String>,
    /// How many peers the node needs.
    pub count: Count,
    /// The model the node prefers, matched against a peer's model.
    pub model: Option<String>,
}

/// The `count` of a node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Count {
    /// This number of peers, 1 or more.
    Exact(u32),
    /// Any number of peers, also none: `count: "*"`.
    Any,
}

impl fmt::Display for Count {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Exact(count) => count.fmt(formatter),
            Self::Any => formatter.write_str("*"),
        }
    }
}

/// Graph folders in `.agent-graph/graphs/` from `start` up to `/`, by name.
/// A nearer folder shadows a farther one with the same name, valid or not.
///
/// The home folder can be a level, and there the graphs that peers sent are
/// kept by their hash. Those, and a folder that starts with a dot, are not
/// graphs of a project.
#[must_use]
pub fn discover_graphs(start: &Path) -> BTreeMap<String, PathBuf> {
    let mut found = discover(start, "graphs");
    found.retain(|name, _| !name.starts_with('.') && !is_hash(name));
    found
}

fn is_hash(name: &str) -> bool {
    name.len() == 64 && name.chars().all(|digit| digit.is_ascii_hexdigit())
}

/// Standalone node folders in `.agent-graph/nodes/` from `start` up to `/`,
/// by name. The nearest one with a name wins. The nodes of a graph are in
/// `<graph>/nodes/` and are not here.
#[must_use]
pub fn discover_nodes(start: &Path) -> BTreeMap<String, PathBuf> {
    discover(start, "nodes")
}

/// The subfolders of `.agent-graph/<kind>/` from `start` up to `/`, by name.
/// The nearest one with a name wins.
fn discover(start: &Path, kind: &str) -> BTreeMap<String, PathBuf> {
    let mut found = BTreeMap::new();
    for level in start.ancestors() {
        // A missing or unreadable level has nothing for us; it must not stop
        // the walk.
        let Ok(entries) = fs::read_dir(level.join(".agent-graph").join(kind)) else {
            continue;
        };
        for (name, path) in subfolders(entries) {
            found.entry(name).or_insert(path);
        }
    }
    found
}

fn subfolders(entries: fs::ReadDir) -> impl Iterator<Item = (String, PathBuf)> {
    entries.flatten().filter_map(|entry| {
        let path = entry.path();
        let name = path.file_name()?.to_str()?.to_string();
        path.is_dir().then_some((name, path))
    })
}

/// Read and validate `<dir>/index.md`. The error is a reason for the user.
///
/// # Errors
///
/// Fails when `index.md` cannot be read or is not a valid node.
pub fn load(dir: &Path) -> Result<Node, String> {
    let content =
        fs::read_to_string(dir.join("index.md")).map_err(|err| format!("index.md: {err}"))?;
    let frontmatter =
        frontmatter::parse(&content).ok_or("index.md has no frontmatter with a `type:` key")?;
    match frontmatter.get("type") {
        Some("Node") => {}
        other => return Err(format!("type is `{}`, must be `Node`", other.unwrap_or(""))),
    }
    let description = frontmatter
        .get("description")
        .filter(|description| !description.is_empty())
        .ok_or("no description")?
        .to_string();
    let tags = match frontmatter.get("tags") {
        None => Vec::new(),
        Some(value) => frontmatter::inline_list(value)
            .ok_or("tags must be an inline list, for example `tags: [a, b]`")?,
    };
    let count = match frontmatter.raw("count") {
        None => Count::Exact(1),
        Some(raw) => parse_count(raw, frontmatter.get("count").unwrap_or(raw))?,
    };
    markdown::check_boundaries(&content)
        .map_err(|(line, reason)| format!("index.md:{line}: {reason}"))?;
    let icon = frontmatter.get("icon").map(str::to_string);
    // The icon reaches the statusline of each peer.
    if icon
        .as_deref()
        .is_some_and(|icon| icon.contains(char::is_control))
    {
        return Err("the icon has a control character".to_string());
    }
    let model = frontmatter.get("model").map(str::to_string);
    Ok(Node {
        description,
        tags,
        icon,
        count,
        model,
    })
}

/// `raw` is the value as written, and `value` is it without quotes. The star
/// must have quotes, because a bare `*` is not valid YAML.
fn parse_count(raw: &str, value: &str) -> Result<Count, String> {
    match raw {
        r#""*""# | "'*'" => Ok(Count::Any),
        "*" => Err(r#"count is `*`, quote it: `count: "*"`"#.to_string()),
        _ => value
            .parse()
            .ok()
            .filter(|count| *count >= 1)
            .map(Count::Exact)
            .ok_or_else(|| {
                format!("count is `{value}`, must be a whole number of 1 or more, or `\"*\"`")
            }),
    }
}
