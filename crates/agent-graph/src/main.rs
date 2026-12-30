mod bundle;
mod gossip;
mod init;
mod mcp;
mod plug;
mod state;
mod team;

use std::collections::BTreeMap;
use std::env;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use agent_graph_core::{graph, include, name as short_name, node};
use agent_graph_topology as topology;
use anyhow::{Context, Result, anyhow, bail};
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
    /// Show a topology full screen, with scroll. For now it is an example tree
    /// with random names. `graph topology` draws a running graph.
    Topology,
    /// Print a new short name, like a git short hash: the default name of a
    /// running graph or standalone node.
    Name,
    /// Serve MCP over stdio for an agent harness: the tools that find graphs
    /// and run them in a gossip.
    Mcp {
        /// Print the server instructions and exit.
        #[arg(long)]
        instructions: bool,
        /// The agent process that owns the gossip session. The default is the
        /// parent process: the harness that starts the server.
        #[arg(long, hide = true)]
        session_pid: Option<u32>,
    },
    /// Register the MCP server with each agent on this machine, and remove the
    /// skills of older versions. Safe to run again. Prints one line per agent:
    /// state, agent, path (tab-separated).
    Plug {
        /// The agent to register with (repeatable). The default is each
        /// detected agent.
        #[arg(long = "agent", value_enum)]
        agents: Vec<plug::Agent>,
    },
    /// Take the MCP server out of each agent.
    Unplug {
        /// The agent to take it out of (repeatable). The default is each agent.
        #[arg(long = "agent", value_enum)]
        agents: Vec<plug::Agent>,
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
    /// Change the name that the statusline shows for the graph of an agent.
    /// The instance name of the graph stays.
    #[command(name = "node-rename")]
    NodeRename {
        /// The pid of the agent.
        #[arg(long)]
        pid: u32,
        /// The new shown name: `A-Z a-z 0-9 . _ @ / -`, with a letter or a
        /// digit first.
        #[arg(long = "name")]
        title: String,
    },
    /// Draw the running graph: one box per peer in its node, and the
    /// edges between them. Prints one `warning:` line per problem to
    /// stderr.
    Topology {
        /// The graph instance name, for example `squad1@main`, or its title.
        /// The default is the graph of `--me`.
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
    if !matches!(
        cli.command,
        Command::Plug { .. } | Command::Unplug { .. } | Command::Mcp { .. }
    ) {
        plug::migrate();
    }
    let cwd = env::current_dir()?;
    let mut stdout = io::stdout().lock();
    let mut stderr = io::stderr();
    match cli.command {
        Command::Graph { command } => run_graph(command, &cwd, &mut stdout, &mut stderr),
        Command::Node { command } => run_node(command, &cwd, &mut stdout, &mut stderr),
        Command::Topology => {
            drop(stdout);
            topology::show().context("cannot show the topology")
        }
        Command::Name => Ok(writeln!(stdout, "{}", short_name::short())?),
        Command::Mcp {
            instructions: true, ..
        } => Ok(write!(stdout, "{}", mcp::INSTRUCTIONS)?),
        Command::Mcp { session_pid, .. } => {
            drop(stdout);
            mcp::run(cwd, session_pid)
        }
        Command::Plug { agents } => plug::plug(&agents, &mut stdout),
        Command::Unplug { agents } => plug::unplug(&agents, &mut stdout),
    }
}

fn run_node(
    command: NodeCommand,
    cwd: &Path,
    stdout: &mut impl Write,
    stderr: &mut impl Write,
) -> Result<()> {
    let nodes = node::discover_nodes(cwd);
    match command {
        NodeCommand::List { tag } => {
            let tag = tag.map(|pattern| Regex::new(&pattern)).transpose()?;
            for (name, dir) in &nodes {
                let node = match node::load(dir) {
                    Ok(node) => node,
                    Err(reason) => {
                        writeln!(stderr, "warning: {}: {reason}", dir.display())?;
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

#[expect(
    clippy::too_many_lines,
    reason = "one arm per command, and each arm is short"
)]
fn run_graph(
    command: GraphCommand,
    cwd: &Path,
    stdout: &mut impl Write,
    stderr: &mut impl Write,
) -> Result<()> {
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
                None => writeln!(
                    stderr,
                    "{} already exists",
                    dir.join(".agent-graph").display()
                )?,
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
                    Err(reason) => writeln!(stderr, "warning: {}: {reason}", dir.display())?,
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
                let node = node::load(&graph::node_dir(dir, vertex)).map_err(|reason| {
                    anyhow!("node `{name}/{}` is not valid: {reason}", vertex.label)
                })?;
                let count = node.count;
                let model = node.model.unwrap_or_default();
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
            let home = env::var_os("HOME").map(PathBuf::from);
            let (source, warnings) =
                topology::draw(&graphs, home.as_deref(), &gossip, instance.as_deref(), &me)?;
            write!(stdout, "{}", drawing(source, mermaid)?)?;
            for warning in warnings {
                writeln!(stderr, "warning: {warning}")?;
            }
        }
        GraphCommand::NodeUp { name, label, pid } => {
            graph_node_up(&graphs, &name, label.as_deref(), pid, stdout)?;
        }
        GraphCommand::NodeDown { pid } => state::remove(pid)?,
        GraphCommand::NodeRename { pid, title } => rename_node(pid, &title)?,
    }
    Ok(())
}

/// Set the shown name of the graph of the agent with `pid`.
fn rename_node(pid: u32, title: &str) -> Result<()> {
    if !short_name::is_title(title) {
        bail!("bad name `{title}`, use only A-Z a-z 0-9 . _ @ / -, a letter or digit first");
    }
    state::rename(pid, title)
}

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

/// Print the graph of `<graph>/<node>`, then the node, and record both for
/// the statusline when there is a pid.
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
    let text = node_text(graph_dir, &dir)?;
    if let Some(pid) = pid {
        state::write(pid, Some((graph_name, &graph)), (node_name, &node), label)?;
    }
    write!(stdout, "{text}")?;
    Ok(())
}

/// The drawing of a Mermaid flowchart, or its source, with one line break at
/// the end.
fn drawing(source: String, mermaid: bool) -> Result<String> {
    let text = if mermaid {
        source
    } else {
        topology::render_mermaid(&source)?
    };
    Ok(format!("{}\n", text.trim_end_matches('\n')))
}

/// The body of the graph, then the body of one of its nodes, with their
/// `@file` includes expanded.
fn node_text(graph_dir: &Path, node_dir: &Path) -> Result<String> {
    let graph = include::expand(graph_dir, &graph_dir.join("index.md"))?;
    let node = include::expand(graph_dir, &node_dir.join("index.md"))?;
    Ok(graph + &node)
}
