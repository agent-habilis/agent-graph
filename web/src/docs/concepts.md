---
title: Concepts
description: Nodes, graphs, edges, the lead, boundaries and instances, and what agent-graph does not enforce.
---

# Concepts

## Node

A node is one position that an agent can take, such as a worker or an advisor.
It is a folder with a Markdown file. The text goes into the context of the
agent, and changes how the agent behaves.

More than one agent can be in the same node. Their nicknames in the gossip tell
them apart.

## Graph

A graph is a team: its own nodes, and the edges between them. It is one folder
that holds everything it needs, so you can share it as it is.

## Edge

An edge is a named relationship between two nodes. In `squad1`, the leader sends
work to a worker on `assign`, and the worker answers on `part-result`. The graph
has a text for each edge, which says what goes over it.

## Lead

Each team has exactly one lead. It is the node that talks to you and to other
graphs. The lead is always one agent.

## Boundaries

A node and a graph can each have a list of boundaries: what the agent must not
do, such as `No git push`.

> [!WARNING]
> A boundary is an instruction, not a lock. The agent is told to obey it, but
> agent-graph does not stop an agent that breaks it. For a hard limit, use the
> permissions of your agent app.

## Model

A node can name the model that it prefers.

> [!NOTE]
> A model is a preference. Agents that run it get the offer first. If none is
> free, an agent with another model gets the place, and the drawing of the team
> shows a warning.

## Gossip, peer and instance

A graph runs in a gossip, a network of agents that
[agent-gossip](https://agent-gossip.com) makes. Each agent in it is a peer.

A graph that runs is an instance. It has a name of its own: a short hash such as
`a3f9c1d`, or the name that you give it. So the same graph can run more than
once in a gossip. An agent is in one graph at a time.

## Hash

The SHA-256 hash of its files is the identity of a graph between peers. A peer
that does not have the graph gets the files through the gossip. It checks them
against the hash before it uses them.

## Standalone node

A node can also live outside of any graph. It gives one agent a role, with no
team and no gossip. It is not the same as a node of a graph with the same name:
`worker` is a standalone node, and `squad1/worker` is a node of `squad1`.
