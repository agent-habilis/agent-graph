mod init;
mod plug;
mod state;

use std::collections::BTreeMap;
use std::env;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use agent_graph_core::{graph, include, name as short_name, node};
use agent_graph_topology as topology;
use anyhow::{Result, anyhow, bail};
use clap::{Parser, Subcommand};
use regex::Regex;

/// Find and print agent graphs and standalone nodes: OKF bundles in
/// `.agent-graph/graphs/` and `.agent-graph/nodes/` from the current
/// directory up to `/`. A graph holds its own nodes in `<graph>/nodes/`. The
/// nearest graph or node with a name wins.
#[derive(Debug, Parser)]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// List, print, and check graphs: folders in `.agent-graph/graphs/`.
    /// Load a node of a graph into an agent. Draw running graphs.
    Graph {
        #[command(subcommand)]
        command: GraphCommand,
    },
    /// List standalone nodes: folders in `.agent-graph/nodes/`. Load one
    /// into an agent.
    Node {
        #[command(subcommand)]
        command: NodeCommand,
    },
    /// Print a new short name, like a git short hash: the default name of a
    /// running graph or standalone node.
    Name,
    /// Install the graph skills into each agent on this machine. Prints one
    /// line per target: state, agent, path (tab-separated).
    Plug {
        /// The agent to install into (repeatable). The default is each
        /// detected agent.
        #[arg(long = "agent", value_enum)]
        agents: Vec<plug::Agent>,
        /// A folder to install into as a skill root (repeatable). With only
        /// `--path`, no agent is touched.
        #[arg(long = "path")]
        paths: Vec<PathBuf>,
    },
    /// Remove the graph skills that `plug` installed. Other skills stay.
    Unplug {
        #[arg(long = "agent", value_enum)]
        agents: Vec<plug::Agent>,
        #[arg(long = "path")]
        paths: Vec<PathBuf>,
    },
}

#[derive(Debug, Subcommand)]
enum GraphCommand {
    /// Print one line per graph: name, description, scope, path
    /// (tab-separated).
    List,
    /// Print the graph's index.md body, with its `@file` includes
    /// expanded.
    Get { name: String },
    /// Print one line per node of the graph: mermaid id, node, `lead` or
    /// `-`, count, preferred model (tab-separated).
    Nodes { name: String },
    /// Print the SHA-256 of the graph folder: the id of the graph
    /// between peers.
    Hash { name: String },
    /// Check one graph, or all graphs. Prints `path:line: reason` per
    /// error.
    Lint { name: Option<String> },
    /// Write the default graphs and nodes into `<dir>/.agent-graph/`. Does nothing if
    /// `.agent-graph` exists.
    Init {
        /// The folder to write into. The default is the current directory.
        dir: Option<PathBuf>,
    },
    /// Print the graph's body, then the body of one of its nodes, with their
    /// `@file` includes expanded.
    #[command(name = "node-up")]
    NodeUp {
        /// The node, as `<graph>/<node>`.
        name: String,
        /// The name of the running graph, for the statusline. Without it,
        /// the statusline shows the name of the graph template.
        #[arg(long = "name")]
        label: Option<String>,
        /// The pid of the agent. Records the graph and the node in
        /// `/tmp/agent-graph/<pid>.json` for the statusline.
        #[arg(long)]
        pid: Option<u32>,
    },
    /// Remove the graph and the node of an agent from the statusline:
    /// `/tmp/agent-graph/<pid>.json`.
    #[command(name = "node-down")]
    NodeDown {
        /// The pid of the agent.
        #[arg(long)]
        pid: u32,
    },
    /// Draw the running graph: one box per peer in its node, and the
    /// edges between them. Prints one `warning:` line per problem to
    /// stderr.
    Topology {
        /// The graph instance name, for example `squad1@main`. The default
        /// is the graph of `--me`.
        #[arg(long = "name")]
        instance: Option<String>,
        /// The output of `agent-gossip meta get`.
        #[arg(long)]
        meta: PathBuf,
        /// The output of `agent-gossip peers`.
        #[arg(long)]
        peers: PathBuf,
        /// The session key of this agent, the `pubkey` of `agent-gossip session`.
        #[arg(long)]
        me: String,
        /// Print the Mermaid source instead of the drawing.
        #[arg(long)]
        mermaid: bool,
    },
}

#[derive(Debug, Subcommand)]
enum NodeCommand {
    /// Print one line per standalone node: name, description, tags, path
    /// (tab-separated). The nodes of a graph are in `graph nodes <graph>`.
    List {
        /// Show only nodes that have a tag that matches this regex.
        #[arg(long)]
        tag: Option<String>,
    },
    /// Print the body of a standalone node, with its `@file` includes
    /// expanded.
    Up {
        /// The name of the standalone node.
        name: String,
        /// The name of this agent as the node, for the statusline. The
        /// default is a new short hash.
        #[arg(long = "name")]
        label: Option<String>,
        /// The pid of the agent. Records the node in
        /// `/tmp/agent-graph/<pid>.json` for the statusline.
        #[arg(long)]
        pid: Option<u32>,
    },
    /// Remove the standalone node of an agent from the statusline:
    /// `/tmp/agent-graph/<pid>.json`.
    Down {
        /// The pid of the agent.
        #[arg(long)]
        pid: u32,
    },
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err:#}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> Result<()> {
    let cwd = env::current_dir()?;
    let mut stdout = io::stdout().lock();
    match cli.command {
        Command::Graph { command } => run_graph(command, &cwd, &mut stdout),
        Command::Node { command } => run_node(command, &cwd, &mut stdout),
        Command::Name => print_lines(&mut stdout, &[short_name::short()]),
        Command::Plug { agents, paths } => print_lines(&mut stdout, &plug::plug(&agents, &paths)?),
        Command::Unplug { agents, paths } => {
            print_lines(&mut stdout, &plug::unplug(&agents, &paths)?)
        }
    }
}

fn run_node(command: NodeCommand, cwd: &Path, stdout: &mut impl Write) -> Result<()> {
    let nodes = node::discover_nodes(cwd);
    match command {
        NodeCommand::List { tag } => {
            let tag = tag.map(|pattern| Regex::new(&pattern)).transpose()?;
            for (name, dir) in &nodes {
                let node = match node::load(dir) {
                    Ok(node) => node,
                    Err(reason) => {
                        eprintln!("warning: {}: {reason}", dir.display());
                        continue;
                    }
                };
                if let Some(tag) = &tag
                    && !node.tags.iter().any(|item| tag.is_match(item))
                {
                    continue;
                }
                writeln!(
                    stdout,
                    "{name}\t{}\t{}\t{}",
                    node.description,
                    node.tags.join(","),
                    dir.display()
                )?;
            }
        }
        NodeCommand::Up { name, label, pid } => {
            let dir = nodes
                .get(&name)
                .ok_or_else(|| anyhow!("node `{name}` not found in .agent-graph/nodes/"))?;
            let node = node::load(dir)
                .map_err(|reason| anyhow!("node `{name}` is not valid: {reason}"))?;
            let text = include::expand(dir, &dir.join("index.md"))?;
            if let Some(pid) = pid {
                state::write(
                    pid,
                    None,
                    (&name, &node),
                    Some(&label.unwrap_or_else(short_name::short)),
                )?;
            }
            write!(stdout, "{text}")?;
        }
        NodeCommand::Down { pid } => state::remove(pid)?,
    }
    Ok(())
}

fn run_graph(command: GraphCommand, cwd: &Path, stdout: &mut impl Write) -> Result<()> {
    let graphs = node::discover_graphs(cwd);
    let find = |name: &str| {
        graphs
            .get(name)
            .ok_or_else(|| anyhow!("graph `{name}` not found"))
    };
    match command {
        GraphCommand::Init { dir } => {
            let dir = dir.unwrap_or_else(|| cwd.to_path_buf());
            match init::init(&dir)? {
                Some(written) => {
                    for path in written {
                        writeln!(stdout, "{}", path.display())?;
                    }
                }
                None => eprintln!("{} already exists", dir.join(".agent-graph").display()),
            }
        }
        GraphCommand::List => {
            for (name, dir) in &graphs {
                match graph::load(dir) {
                    Ok(graph) => writeln!(
                        stdout,
                        "{name}\t{}\t{}\t{}",
                        graph.description,
                        graph.scope,
                        dir.display()
                    )?,
                    Err(reason) => eprintln!("warning: {}: {reason}", dir.display()),
                }
            }
        }
        GraphCommand::Get { name } => {
            let dir = find(&name)?;
            graph::load(dir).map_err(|reason| anyhow!("graph `{name}` is not valid: {reason}"))?;
            write!(stdout, "{}", include::expand(dir, &dir.join("index.md"))?)?;
        }
        GraphCommand::Hash { name } => {
            writeln!(stdout, "{}", graph::hash(find(&name)?)?)?;
        }
        GraphCommand::Nodes { name } => {
            let dir = find(&name)?;
            let graph = graph::load(dir)
                .map_err(|reason| anyhow!("graph `{name}` is not valid: {reason}"))?;
            for vertex in graph
                .vertices
                .iter()
                .filter(|vertex| vertex.subgraph.is_some())
            {
                let node = node::load(&graph::node_dir(dir, vertex)).ok();
                let count = node.as_ref().map_or(1, |node| node.count);
                let model = node.and_then(|node| node.model).unwrap_or_default();
                let lead = if vertex.lead { "lead" } else { "-" };
                writeln!(
                    stdout,
                    "{}\t{name}/{}\t{lead}\t{count}\t{model}",
                    vertex.id, vertex.label
                )?;
            }
        }
        GraphCommand::Lint { name: only } => {
            let targets: Vec<(&String, &PathBuf)> = match &only {
                Some(name) => vec![(name, find(name)?)],
                None => graphs.iter().collect(),
            };
            let mut count = 0;
            for (_, dir) in targets {
                let path = dir.join("index.md");
                let errors = match graph::load(dir) {
                    Ok(graph) => graph::lint(dir, &graph),
                    Err(reason) => vec![(1, reason)],
                };
                for (line, reason) in &errors {
                    writeln!(stdout, "{}:{line}: {reason}", path.display())?;
                }
                count += errors.len();
            }
            if count > 0 {
                bail!("{count} errors in graphs");
            }
        }
        GraphCommand::Topology {
            instance,
            meta,
            peers,
            me,
            mermaid,
        } => {
            let gossip = topology::Gossip::read(&meta, &peers)?;
            draw_topology(&graphs, &gossip, instance.as_deref(), &me, mermaid, stdout)?;
        }
        GraphCommand::NodeUp { name, label, pid } => {
            graph_node_up(&graphs, &name, label.as_deref(), pid, stdout)?;
        }
        GraphCommand::NodeDown { pid } => state::remove(pid)?,
    }
    Ok(())
}

/// Print the graph of `<graph>/<node>`, then the node, and record both for
/// the statusline when there is a pid.
/// Find the folder of the node `<graph>/<node>`. Returns the graph name, the
/// node name, the graph folder, and the node folder.
fn find_graph_node<'a>(
    graphs: &'a BTreeMap<String, PathBuf>,
    name: &'a str,
) -> Result<(&'a str, &'a str, &'a Path, PathBuf)> {
    let (graph_name, node_name) = name
        .split_once('/')
        .ok_or_else(|| anyhow!("node `{name}` not found, use `<graph>/<node>`"))?;
    let graph_dir = graphs
        .get(graph_name)
        .ok_or_else(|| anyhow!("graph `{graph_name}` not found"))?;
    let dir = graph_dir.join("nodes").join(node_name);
    // A node name is one folder name: no `/`, and not `.` or `..`.
    if node_name.contains('/') || matches!(node_name, "" | "." | "..") || !dir.is_dir() {
        bail!("node `{name}` not found");
    }
    Ok((graph_name, node_name, graph_dir, dir))
}

fn graph_node_up(
    graphs: &BTreeMap<String, PathBuf>,
    name: &str,
    label: Option<&str>,
    pid: Option<u32>,
    stdout: &mut impl Write,
) -> Result<()> {
    let (graph_name, node_name, graph_dir, dir) = find_graph_node(graphs, name)?;
    let node =
        node::load(&dir).map_err(|reason| anyhow!("node `{name}` is not valid: {reason}"))?;
    let graph = graph::load(graph_dir)
        .map_err(|reason| anyhow!("graph `{graph_name}` is not valid: {reason}"))?;
    let mut text = include::expand(graph_dir, &graph_dir.join("index.md"))?;
    text += &include::expand(graph_dir, &dir.join("index.md"))?;
    if let Some(pid) = pid {
        state::write(pid, Some((graph_name, &graph)), (node_name, &node), label)?;
    }
    write!(stdout, "{text}")?;
    Ok(())
}

/// Draw the running graph `instance`, or the graph of `me`, and print its
/// warnings to stderr.
fn draw_topology(
    graphs: &BTreeMap<String, PathBuf>,
    gossip: &topology::Gossip,
    instance: Option<&str>,
    me: &str,
    mermaid: bool,
    stdout: &mut impl Write,
) -> Result<()> {
    let (source, warnings) = topology::draw(graphs, gossip, instance, me)?;
    for warning in warnings {
        eprintln!("warning: {warning}");
    }
    let mut text = if mermaid {
        source
    } else {
        topology::render_mermaid(&source)?
    };
    if !text.ends_with('\n') {
        text.push('\n');
    }
    write!(stdout, "{text}")?;
    Ok(())
}

fn print_lines(stdout: &mut impl Write, lines: &[String]) -> Result<()> {
    for line in lines {
        writeln!(stdout, "{line}")?;
    }
    Ok(())
}
