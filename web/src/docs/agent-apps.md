---
title: Agent apps and tools
description: The agent apps that agent-graph works with, how to connect them, and the tools and prompts they get.
---

# Agent apps and tools

`agent-graph mcp` is an MCP server on stdio. It is how an agent uses
agent-graph.

## Connect an app

```sh
agent-graph plug
```

It finds these apps, and skips the ones that are not on the computer:

| App | Name for `--agent` |
|---|---|
| Claude Code | `claude-code` |
| Codex | `codex` |
| agy | `agy` |
| Claude Desktop | `claude-desktop` |
| pi | `pi` |
| Cursor | `cursor` |
| opencode | `opencode` |

To connect only one of them:

```sh
agent-graph plug --agent codex
```

Start a new session after it. To take the server out of every app again:

```sh
agent-graph unplug
```

Any other MCP client on stdio can run the server too. Its command is
`agent-graph mcp`.

## Tools

You do not call these yourself. Say what you want, and the agent takes the right
one.

| Tool | What it does |
|---|---|
| `graph_list` | Lists the graphs and the standalone nodes |
| `graph_show` | Shows one graph: its nodes and its text |
| `graph_lint` | Checks one graph, or every graph |
| `graph_init` | Writes the starter teams into the project |
| `graph_up` | Starts a graph, and offers its places |
| `graph_join` | Takes the node of an offer |
| `graph_advance` | Approves the agents that took their node, and offers a declined place again |
| `graph_invite` | Offers a node to one more agent |
| `graph_rename` | Changes the name that a running graph shows |
| `graph_topology` | Draws a running graph |
| `graph_leave` | Leaves the node |
| `graph_down` | Stops a running graph |
| `node_up` | Takes a standalone node |
| `node_down` | Leaves a standalone node |

## Prompts

The server also has 4 MCP prompts: `up`, `invite`, `topology` and `down`. An app
that shows prompts has them as commands.
