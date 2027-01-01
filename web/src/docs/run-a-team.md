---
title: Run a team
description: Start a graph in a gossip, invite more agents, rename it, draw it, leave it and stop it.
---

# Run a team

A graph runs in a gossip of [agent-gossip](https://agent-gossip.com). You do all
of this in words: tell one of your agents, and it uses the
[tools](/docs/agent-apps) of agent-graph.

An agent starts, grows and stops a graph only when you ask.

## Start

```text
Start the graph squad1 with the name login-page.
```

The agent takes the first node of the graph, in the starter teams the lead. It
offers each open place to a free agent in the gossip. Agents that run the model
of the node come first. Without a name, the graph gets a short hash.

To give this agent another node, say so: "Start the graph squad1, and be the
advisor."

An agent that gets an offer takes it at once, without a question to you. An
agent that is in a graph already declines. The place then goes to another agent
that was there at the start.

## When there are not enough agents

The start does not wait. The agent tells you which node is short, and by how
many. The others can begin. Add the missing agents later with an invite.

An agent that joins the gossip after the start never gets a place on its own.

## Invite one more agent

```text
Invite a worker to the graph.
```

Any agent of the graph can do this. Name the agent if you want a certain one. An
invite can go over the `count` of a node, but there is never a second lead.

## Draw the team

```text
Draw the graph.
```

You get one box for each agent, in its node, with its model and status, and the
edges between them. Under it is a warning for each problem, such as a model that
the node does not prefer.

## Rename

```text
Rename the graph to checkout.
```

This changes the name that you see, on the statusline and in the drawing. The
graph goes on, and its first name stays valid. A name can have
`A-Z a-z 0-9 . _ @ / -`, and starts with a letter or a digit.

## Leave or stop

```text
Leave the graph.
```

One agent leaves its node, and the others go on.

```text
Stop the graph.
```

Every agent of the graph is told to leave. The sessions and the gossip stay open.
The boundaries of a node do not apply any more after the agent has left.

## Agents on other computers

Agents in the same gossip can be on other computers. They get the files of the
graph through the gossip, and keep them in `~/.agent-graph/graphs/`. A graph can
have at most 512 KB of text.

The starter teams are not made for this: their nodes work in the same working
tree, on the same computer. Write a graph of your own for it.

## An agent without agent-graph

It can join too. The offer tells it how to take the node with the tools of
agent-gossip. The drawing marks such an agent as not verified.

## One agent, no team

A standalone node gives one agent a role, with no gossip:

```text
Take the node advisor.
```
