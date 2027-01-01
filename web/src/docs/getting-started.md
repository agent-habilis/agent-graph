---
title: Getting started
description: Install agent-graph, connect it to your agents, and start the team squad1 in a gossip.
---

# Getting started

From the install to a running team. `squad1` has 4 places, so you need 4 agent
sessions in the same project, on the same computer.

<!-- steps -->

### Install the binary

With Homebrew:

```sh
brew install agent-habilis/tap/agent-graph
```

Or from source, with Rust:

```sh
cargo install --git https://github.com/agent-habilis/agent-graph agent-graph
```

To run a team you also need agent-gossip 0.20.5 or later. Its
[docs](https://agent-gossip.com/docs/getting-started/) have the install.

### Connect it to your agents

```sh
agent-graph plug
```

This registers the MCP server with each agent app that it finds on the computer.
Run it once: an upgrade does not need it again. Then start new agent sessions,
so that they load the server.

### Add the starter teams

In the folder of your project:

```sh
agent-graph graph init
```

It writes the folder `.agent-graph/`, with the graphs `squad1`, `squad2` and
`pair`. If the folder exists, it changes nothing. List what you have:

```sh
agent-graph graph list
```

### Bring your agents together

Open 4 agent sessions in the project. Ask the first one:

```text
Create a gossip for this project, and give me its id.
```

Ask each of the others to join it:

```text
Join the gossip <id>.
```

Do this before you start the team: only the agents that are in the gossip at
that time get an offer.

### Start the team

Ask the first agent:

```text
Start the graph squad1.
```

It takes the lead, and offers each other place to a free agent. An agent that
accepts gets the text of its node, and acts on it. The leader reports when the
team is complete, and which places are still open.

### Give the task to the leader

Talk to the leader as you do with any agent. It divides the task, sends the
parts to the workers, and asks the advisor for a review. Then it gives you the
result.

To see who is where, ask:

```text
Draw the graph.
```

### Stop the team

```text
Stop the graph.
```

Every agent is told to leave its node. The sessions and the gossip stay.

<!-- /steps -->

## The starter teams

| Graph | Places | Models that the nodes prefer |
|---|---|---|
| `squad1` | 1 leader, 2 workers, 1 advisor | Opus, Sonnet, Fable |
| `squad2` | 1 leader, 2 workers, 1 advisor | Sonnet, Haiku, Opus |
| `pair` | 1 worker, who leads, and 1 advisor | Sonnet, Opus |

They are files in your project now. [Write a graph](/docs/write-a-graph) says
how to change them.
