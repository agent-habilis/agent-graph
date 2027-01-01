---
title: Commands
description: Every command of agent-graph, the file for a statusline, and the exit codes.
---

# Commands

The command line finds, checks and prints graphs. To run a team, talk to your
agent: see [Run a team](/docs/run-a-team). `agent-graph help` shows all options.

## Setup

| Command | What it does |
|---|---|
| `agent-graph plug` | Registers the MCP server with each agent app. `--agent <name>` takes one |
| `agent-graph unplug` | Takes the server out again. It takes `--agent` too |
| `agent-graph mcp` | The MCP server. Your agent app starts it |
| `agent-graph mcp --instructions` | Prints what the server tells the agent |
| `agent-graph name` | Prints a new short hash, as a graph with no name gets |

## Graphs

| Command | What it does |
|---|---|
| `agent-graph graph init [<dir>]` | Writes the starter teams into `<dir>/.agent-graph/` |
| `agent-graph graph list` | Name, description, scope and path of each graph |
| `agent-graph graph get <graph>` | The text of the graph |
| `agent-graph graph nodes <graph>` | Id, node, `lead` or `-`, count and model of each node |
| `agent-graph graph lint [<graph>]` | One line for each error |
| `agent-graph graph hash <graph>` | The SHA-256 hash of the graph |
| `agent-graph graph node-up <graph>/<node>` | The text that an agent in this node gets |
| `agent-graph graph topology` | Draws a running graph from files with the meta and the peers of a gossip |

For example:

```sh
agent-graph graph nodes squad1
```

```tsv
leader	squad1/leader	lead	1	opus
worker	squad1/worker	-	2	sonnet
advisor	squad1/advisor	-	1	fable
```

The columns have a tab between them. `list` skips a graph that is not valid, and
writes a warning to stderr.

## Standalone nodes

| Command | What it does |
|---|---|
| `agent-graph node list` | Name, description, tags and path of each node |
| `agent-graph node list --tag <regex>` | Only nodes with a tag that matches |
| `agent-graph node up <node>` | The text of the node |

`--tag go` also matches `mongo`. For the exact word, use `--tag '^go$'`.

## Statusline

When an agent takes a node, agent-graph writes `/tmp/agent-graph/<pid>.json`. A
script for a statusline can read it. `pid` is the process of the agent app:

```json
{"graph":"squad1","name":"login-page","node":"worker","pid":123}
```

`name` is the name of the running graph. A standalone node has no `graph`. A
graph or a node with an `icon` also gives `graph_icon` or `node_icon`.

These commands write the same file by hand:

| Command | What it does |
|---|---|
| `agent-graph graph node-up <graph>/<node> --pid <pid> --name <name>` | Writes it for a node of a graph |
| `agent-graph graph node-rename --pid <pid> --name <name>` | Changes the name in it |
| `agent-graph graph node-down --pid <pid>` | Removes it |
| `agent-graph node up <node> --pid <pid>` | Writes it for a standalone node |
| `agent-graph node down --pid <pid>` | Removes it |

## Exit codes

- `0`: success.
- `1`: an error, such as a node that does not exist, or errors that `graph lint`
  found.
- `2`: the command line is not right, such as an unknown option.
