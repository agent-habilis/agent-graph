//! `agent-graph mcp`: the MCP server over stdio. A failure of a tool is an
//! error result, never a protocol error.

use std::os::unix::process::parent_id;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{
    CallToolResult, ContentBlock, Implementation, PromptMessage, Role, ServerCapabilities,
    ServerConfig,
};
use rmcp::transport::stdio;
use rmcp::{
    ServerHandler, ServiceExt, prompt, prompt_handler, prompt_router, schemars, tool, tool_handler,
    tool_router,
};
use serde::Deserialize;

use crate::gossip::{Binary, Run};
use crate::{GraphCommand, NodeCommand, run_graph, run_node, team};

/// What the server tells the agent on connect.
pub(crate) const INSTRUCTIONS: &str = include_str!("instructions.md");

/// The MCP server of one agent session.
#[derive(Clone)]
pub(crate) struct Server {
    cwd: PathBuf,
    pid: u32,
    run: Arc<dyn Run>,
    /// One call at a time: two calls that both offer the open places would
    /// offer each one twice.
    turn: Arc<Mutex<()>>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct DirArgs {
    /// Absolute path of your worktree. Default: the working folder of the server.
    dir: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct ShowArgs {
    /// The graph, from `graph_list`.
    graph: String,
    /// Absolute path of your worktree. Default: the working folder of the server.
    dir: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct LintArgs {
    /// The graph to check. Default: every graph.
    graph: Option<String>,
    /// Absolute path of your worktree. Default: the working folder of the server.
    dir: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct InitArgs {
    /// Absolute path of the project: the root of its git worktree.
    dir: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct UpArgs {
    /// The graph to start, from `graph_list`.
    graph: String,
    /// The id of the node that you take. Default: the first node of the graph.
    node: Option<String>,
    /// A name for the running graph, only if the user gives one. Default: a
    /// short hash.
    name: Option<String>,
    /// Absolute path of your worktree. Default: the working folder of the server.
    dir: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct InviteArgs {
    /// The id of the node to offer.
    node: String,
    /// The nickname of the peer. Default: a free peer, one with the model that
    /// the node prefers first.
    peer: Option<String>,
    /// Absolute path of your worktree. Default: the working folder of the server.
    dir: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct JoinArgs {
    /// The id of the gossip task that holds the node offer.
    task_id: String,
    /// Absolute path of your worktree. Default: the working folder of the server.
    dir: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct TopologyArgs {
    /// The name of the running graph, or the name that `graph_rename` gave it.
    /// Default: the graph that you are in.
    name: Option<String>,
    /// Return the Mermaid source instead of the drawing.
    mermaid: Option<bool>,
    /// Absolute path of your worktree. Default: the working folder of the server.
    dir: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct NameArgs {
    /// The name of the running graph, or the name that `graph_rename` gave it.
    /// Default: the graph that you are in.
    name: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct RenameArgs {
    /// The new shown name: `A-Z a-z 0-9 . _ @ / -`, a letter or a digit first.
    name: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct NodeUpArgs {
    /// The standalone node, from `graph_list`.
    node: String,
    /// A name for you as the node, only if the user gives one. Default: a short
    /// hash.
    name: Option<String>,
    /// Absolute path of your worktree. Default: the working folder of the server.
    dir: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct NoArgs {}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct UpPromptArgs {
    /// The graph to start.
    graph: String,
    /// The node that this agent takes.
    node: Option<String>,
    /// A name for the running graph.
    name: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct InvitePromptArgs {
    /// The node to offer.
    node: String,
    /// The peer to invite.
    peer: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct NamePromptArgs {
    /// The name of the running graph.
    name: Option<String>,
}

impl Server {
    /// Run `work` on a blocking thread in `dir`, and turn its outcome into a
    /// tool result.
    async fn work(
        &self,
        dir: Option<String>,
        work: impl FnOnce(&team::Env<'_>) -> Result<String> + Send + 'static,
    ) -> CallToolResult {
        let server = self.clone();
        let outcome = tokio::task::spawn_blocking(move || {
            // A panic of an earlier call leaves nothing half done in memory.
            let _turn = server.turn.lock().unwrap_or_else(PoisonError::into_inner);
            let cwd = match dir.map(PathBuf::from) {
                None => server.cwd.clone(),
                Some(dir) if dir.is_absolute() => dir,
                Some(dir) => bail!("dir must be an absolute path, not {}", dir.display()),
            };
            let home = std::env::var_os("HOME").context("`$HOME` is not set")?;
            work(&team::Env {
                cwd,
                home: home.into(),
                pid: server.pid,
                run: server.run.as_ref(),
                pause: Duration::from_secs(1),
            })
        })
        .await;
        match outcome
            .map_err(anyhow::Error::from)
            .and_then(|result| result)
        {
            Ok(text) => CallToolResult::success(vec![ContentBlock::text(text)]),
            Err(error) => CallToolResult::error(vec![ContentBlock::text(format!("{error:#}"))]),
        }
    }
}

/// The output of a CLI command as the text of a tool: stdout, then the
/// warnings, then the error.
fn output(command: impl FnOnce(&mut Vec<u8>, &mut Vec<u8>) -> Result<()>) -> Result<String> {
    let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
    let outcome = command(&mut stdout, &mut stderr);
    stdout.append(&mut stderr);
    let text = String::from_utf8(stdout)?;
    match outcome {
        Ok(()) => Ok(text),
        Err(error) if text.is_empty() => Err(error),
        Err(error) => bail!("{text}{error:#}"),
    }
}

fn list(env: &team::Env<'_>) -> Result<String> {
    let graphs = output(|out, err| run_graph(GraphCommand::List, &env.cwd, out, err))?;
    let nodes = output(|out, err| run_node(NodeCommand::List { tag: None }, &env.cwd, out, err))?;
    let or_none = |text: String| {
        if text.is_empty() {
            "none\n".to_string()
        } else {
            text
        }
    };
    Ok(format!(
        "Graphs (name, description, scope, path):\n{}\nStandalone nodes (name, description, tags, path):\n{}",
        or_none(graphs),
        or_none(nodes)
    ))
}

/// The node tools are for a standalone node: a node of a graph has a meta
/// entry in the gossip too, which only `graph_leave` clears.
fn standalone_only(pid: u32) -> Result<()> {
    if crate::state::is_in_graph(pid) {
        bail!("you are in a node of a graph: call graph_leave first");
    }
    Ok(())
}

fn show(env: &team::Env<'_>, graph: &str) -> Result<String> {
    let name = || graph.to_string();
    let nodes =
        output(|out, err| run_graph(GraphCommand::Nodes { name: name() }, &env.cwd, out, err))?;
    let body =
        output(|out, err| run_graph(GraphCommand::Get { name: name() }, &env.cwd, out, err))?;
    Ok(format!(
        "Nodes (id, node, lead, count, preferred model):\n{nodes}\n{body}"
    ))
}

#[tool_router]
impl Server {
    #[tool(
        description = "List the graphs and the standalone nodes that the project can see. A graph is a team of agents, and a node is one position in it."
    )]
    async fn graph_list(&self, Parameters(args): Parameters<DirArgs>) -> CallToolResult {
        self.work(args.dir, list).await
    }

    #[tool(
        description = "Show one graph: its nodes, with the count and the model that each one wants, and its text."
    )]
    async fn graph_show(&self, Parameters(args): Parameters<ShowArgs>) -> CallToolResult {
        self.work(args.dir, move |env| show(env, &args.graph)).await
    }

    #[tool(
        description = "Check one graph or every graph. Use after you edit files in .agent-graph/."
    )]
    async fn graph_lint(&self, Parameters(args): Parameters<LintArgs>) -> CallToolResult {
        self.work(args.dir, move |env| {
            let command = GraphCommand::Lint { name: args.graph };
            let text = output(|out, err| run_graph(command, &env.cwd, out, err))?;
            Ok(if text.is_empty() {
                "no errors".to_string()
            } else {
                text
            })
        })
        .await
    }

    #[tool(
        description = "Create the starter .agent-graph/ folder in a project: the graphs squad1, squad2 and pair, and the standalone nodes worker and advisor. Changes nothing if the folder exists. Use only when the user asks for it."
    )]
    async fn graph_init(&self, Parameters(args): Parameters<InitArgs>) -> CallToolResult {
        self.work(Some(args.dir), |env| {
            let command = GraphCommand::Init { dir: None };
            output(|out, err| run_graph(command, &env.cwd, out, err))
        })
        .await
    }

    #[tool(
        description = "Start a graph in the gossip of this session. You take one node, and each open place is offered to a free peer that is in the gossip now. A node with the count `*` is not offered: use graph_invite for it, once per peer, when the user asks. Returns the text of your node: act on it. Use only when the user asks for it."
    )]
    async fn graph_up(&self, Parameters(args): Parameters<UpArgs>) -> CallToolResult {
        self.work(args.dir, move |env| {
            team::up(env, &args.graph, args.node.as_deref(), args.name.as_deref())
        })
        .await
    }

    #[tool(
        description = "Take the node that a peer offers you in a gossip task with a label that starts with `graph ·`. Call it at once, without a question to the user. It answers the task for you, and returns the text of your node: act on it."
    )]
    async fn graph_join(&self, Parameters(args): Parameters<JoinArgs>) -> CallToolResult {
        self.work(args.dir, move |env| team::join(env, &args.task_id))
            .await
    }

    #[tool(
        description = "Move your running graph on: approve each peer that took its node, and offer a declined place to another peer that was there at the start. Call it when a message arrives on a task that you opened with a label that starts with `graph ·`, and when a broadcast says that your graph is shown as another name. Safe to call again."
    )]
    async fn graph_advance(&self, Parameters(args): Parameters<DirArgs>) -> CallToolResult {
        self.work(args.dir, team::advance).await
    }

    #[tool(
        description = "Offer a node of your running graph to one more peer. The node can get more peers than its count, and this is how a node with the count `*` gets each peer. Use only when the user asks for it."
    )]
    async fn graph_invite(&self, Parameters(args): Parameters<InviteArgs>) -> CallToolResult {
        self.work(args.dir, move |env| {
            team::invite(env, &args.node, args.peer.as_deref())
        })
        .await
    }

    #[tool(
        description = "Change the shown name of your running graph, in the statusline and the drawing of every peer. The graph goes on. Use only when the user asks for it. If a peer still shows the old name, call it again with the same name."
    )]
    async fn graph_rename(&self, Parameters(args): Parameters<RenameArgs>) -> CallToolResult {
        self.work(None, move |env| team::rename(env, &args.name))
            .await
    }

    #[tool(
        description = "Draw a running graph: one box per peer in its node, with its model and status, and a warning line for each problem. Show the drawing to the user without changes, in a `text` fence, and the warnings below it."
    )]
    async fn graph_topology(&self, Parameters(args): Parameters<TopologyArgs>) -> CallToolResult {
        self.work(args.dir, move |env| {
            team::draw(env, args.name.as_deref(), args.mermaid.unwrap_or(false))
        })
        .await
    }

    #[tool(
        description = "Leave your node. The graph goes on with the other peers. Use when the user asks for it, or when a broadcast says that your graph is down: then give the name of that graph."
    )]
    async fn graph_leave(&self, Parameters(args): Parameters<NameArgs>) -> CallToolResult {
        self.work(None, move |env| team::leave(env, args.name.as_deref()))
            .await
    }

    #[tool(
        description = "Stop a running graph: every peer is told to leave it, and you leave it too. Use only when the user asks for it."
    )]
    async fn graph_down(&self, Parameters(args): Parameters<NameArgs>) -> CallToolResult {
        self.work(None, move |env| team::down(env, args.name.as_deref()))
            .await
    }

    #[tool(
        description = "Take a standalone node, outside of any graph and gossip. Returns its text: act as this node from now on, and obey each item of each `## Boundaries` section."
    )]
    async fn node_up(&self, Parameters(args): Parameters<NodeUpArgs>) -> CallToolResult {
        self.work(args.dir, move |env| {
            standalone_only(env.pid)?;
            let command = NodeCommand::Up {
                name: args.node,
                label: args.name,
                pid: Some(env.pid),
            };
            output(|out, err| run_node(command, &env.cwd, out, err))
        })
        .await
    }

    #[tool(
        description = "Leave your standalone node. Then stop acting as it: its boundaries do not apply any more. For a node of a graph, use graph_leave."
    )]
    async fn node_down(&self, Parameters(NoArgs {}): Parameters<NoArgs>) -> CallToolResult {
        self.work(None, |env| {
            standalone_only(env.pid)?;
            crate::state::remove(env.pid)?;
            Ok("Left the node. Stop acting as it.".to_string())
        })
        .await
    }
}

fn ask(text: String) -> Vec<PromptMessage> {
    vec![PromptMessage::new(Role::User, ContentBlock::text(text))]
}

/// ` <word> <value>`, or nothing without a value.
fn clause(word: &str, value: Option<String>) -> String {
    value.map_or_else(String::new, |value| format!(" {word} {value}"))
}

#[prompt_router]
impl Server {
    #[prompt(
        name = "up",
        description = "Start a graph in the gossip of this session."
    )]
    async fn up_prompt(&self, Parameters(args): Parameters<UpPromptArgs>) -> Vec<PromptMessage> {
        ask(format!(
            "Start the graph {}{}{} with graph_up. Then act as the node that it gives you, and call graph_advance each time a peer answers, until no offer is open.",
            args.graph,
            clause("in the node", args.node),
            clause("with the name", args.name)
        ))
    }

    #[prompt(
        name = "invite",
        description = "Offer a node of the running graph to one more peer."
    )]
    async fn invite_prompt(
        &self,
        Parameters(args): Parameters<InvitePromptArgs>,
    ) -> Vec<PromptMessage> {
        ask(format!(
            "Offer the node {}{} with graph_invite. Call graph_advance when the peer answers, then tell me the outcome in one line.",
            args.node,
            clause("to the peer", args.peer)
        ))
    }

    #[prompt(name = "topology", description = "Draw a running graph.")]
    async fn topology_prompt(
        &self,
        Parameters(args): Parameters<NamePromptArgs>,
    ) -> Vec<PromptMessage> {
        ask(format!(
            "Draw the running graph{} with graph_topology. Show the drawing without changes in a text fence, then its warnings.",
            clause("with the name", args.name)
        ))
    }

    #[prompt(name = "down", description = "Stop a running graph.")]
    async fn down_prompt(
        &self,
        Parameters(args): Parameters<NamePromptArgs>,
    ) -> Vec<PromptMessage> {
        ask(format!(
            "Stop the running graph{} with graph_down.",
            clause("with the name", args.name)
        ))
    }
}

#[tool_handler]
#[prompt_handler]
#[expect(
    clippy::unused_async_trait_impl,
    reason = "the handler macros write these functions"
)]
impl ServerHandler for Server {
    fn get_info(&self) -> ServerConfig {
        let mut config = ServerConfig::new(
            ServerCapabilities::builder()
                .enable_tools()
                .enable_prompts()
                .build(),
        );
        config.server_info = Implementation::new("agent-graph", env!("CARGO_PKG_VERSION"));
        config.instructions = Some(INSTRUCTIONS.to_string());
        config
    }
}

/// The name of every tool, for the harness that grants each one by name.
pub(crate) fn tool_names() -> Vec<String> {
    Server::tool_router()
        .list_all()
        .into_iter()
        .map(|tool| tool.name.into_owned())
        .collect()
}

/// Serve MCP on stdin and stdout until the client goes.
pub(crate) fn run(cwd: PathBuf, session_pid: Option<u32>) -> Result<()> {
    let server = Server {
        cwd,
        // Read once: after the harness ends, the parent is another process.
        pid: session_pid.unwrap_or_else(parent_id),
        run: Arc::new(Binary),
        turn: Arc::default(),
    };
    tokio::runtime::Runtime::new()?.block_on(async {
        server.serve(stdio()).await?.waiting().await?;
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_instructions_name_only_tools_that_exist() {
        let tools = tool_names();
        for word in INSTRUCTIONS.split('`').skip(1).step_by(2) {
            if word.starts_with("graph_") || word.starts_with("node_") {
                assert!(tools.iter().any(|tool| tool == word), "{word}");
            }
        }
    }

    /// Claude Code cuts the instructions of a server, and the description of each tool, after 4096
    /// UTF-16 code units, each text by itself. Seen with 2.1.355. The descriptions of parameters
    /// arrive whole, so this does not count them. The reserve under 4096 is for the next rules.
    const INSTRUCTIONS_MAX: usize = 3500;
    const DESCRIPTION_MAX: usize = 4096;

    fn utf16_len(text: &str) -> usize {
        text.encode_utf16().count()
    }

    #[test]
    fn the_instructions_and_the_descriptions_arrive_whole() {
        let length = utf16_len(INSTRUCTIONS);
        assert!(
            length <= INSTRUCTIONS_MAX,
            "the instructions have {length} of {INSTRUCTIONS_MAX} UTF-16 units. A harness cuts what \
             is past its limit, and no agent learns those rules: move a rule to the description of \
             its tool"
        );
        let tools = Server::tool_router().list_all();
        assert!(!tools.is_empty(), "the router has no tools");
        for tool in tools {
            let described = utf16_len(tool.description.as_deref().unwrap_or_default());
            assert!(
                described <= DESCRIPTION_MAX,
                "the description of {} has {described} of {DESCRIPTION_MAX} UTF-16 units, and a \
                 harness cuts what is past that",
                tool.name
            );
        }
    }
}
