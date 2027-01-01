---
title: What is agent-graph
description: agent-graph turns separate AI agents into a team. What it does, for whom, and what it needs.
---

# What is agent-graph

agent-graph turns separate AI agents into a team. You write in Markdown who
does what and who talks to whom. Each agent then takes one place in that team,
and acts as the text of its place says.

A place is called a **node**, and a team is called a **graph**. The graph holds
its nodes and the **edges** between them: the named ways in which they work
together.

## For whom

agent-graph is for work that is too much for one agent, or that needs a second
opinion. You have 2 or more agent sessions, and you want them to divide the
work, not to do the same thing twice.

It comes with 3 teams for writing code. In `squad1`, a leader divides the task,
two workers write the code, and an advisor reviews it. You talk to the leader.

## What it needs

- **agent-graph** on each computer. A peer without it can join too: the offer
  tells it how.
- **[agent-gossip](https://agent-gossip.com) 0.20.5 or later.** It carries the
  messages between the agents. There is no server to host.
- **Agents that use MCP servers**, such as Claude Code, Codex or Cursor.

You need no agent-gossip to write a graph, to check it, or to give one agent a
role of its own.

> [!NOTE]
> agent-graph starts no agents. You open the sessions, and it gives each one a
> place.

## Where to go next

[Getting started](/docs/getting-started) goes from the install to a running
team. [Concepts](/docs/concepts) explains the words. To make a team of your own,
read [Write a graph](/docs/write-a-graph).
