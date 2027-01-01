---
title: Getting started
description: Install agent-graph, connect it to your agents, and start the team squad1 in a gossip.
---

# Getting started

From the install to a running team.

## Install

### With Homebrew

On macOS and Linux:

```sh
brew install agent-habilis/tap/agent-graph
```

On Linux, this and the prebuilt binary need glibc 2.39 or newer, as in Ubuntu
24.04 and Debian 13.

### With a prebuilt binary

Each [release](https://github.com/agent-habilis/agent-graph/releases/latest) has an
archive for 4 kinds of machine:

| Machine | Target |
|---|---|
| macOS, Apple silicon | `aarch64-apple-darwin` |
| macOS, Intel | `x86_64-apple-darwin` |
| Linux, arm64 | `aarch64-unknown-linux-gnu` |
| Linux, x86_64 | `x86_64-unknown-linux-gnu` |

Set the `target` of your machine:

```sh
target=aarch64-apple-darwin
```

Then download the newest release, check it, and put the program in
`~/.local/bin`:

```sh
url=https://github.com/agent-habilis/agent-graph/releases
tag=$(basename "$(curl -fsSLo /dev/null -w '%{url_effective}' "$url/latest")")
file=agent-graph-$tag-$target
curl -fLO "$url/download/$tag/$file.tar.gz"
curl -fLO "$url/download/$tag/$file.sha256"
mkdir -p ~/.local/bin
shasum -a 256 -c "$file.sha256" && tar xzf "$file.tar.gz" -C ~/.local/bin
```

If your Linux has no `shasum`, write `sha256sum` in place of `shasum -a 256`.
`~/.local/bin` must be in your `PATH`.

### With Cargo

Cargo builds it from the source and puts it in `~/.cargo/bin`. You need
[Rust](https://rustup.rs).

```sh
cargo install --git https://github.com/agent-habilis/agent-graph agent-graph
```

### From a clone

To change the code, or to run what is not released yet. You need
[Rust](https://rustup.rs).

```sh
git clone https://github.com/agent-habilis/agent-graph
cd agent-graph
cargo task install
```

### agent-gossip

To run a team you also need agent-gossip 0.20.5 or later. Its
[docs](https://agent-gossip.com/docs/getting-started/) have the install.

## Start a team

`squad1` has 4 places, so you need 4 agent sessions in the same project, on the
same computer.

<!-- steps -->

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
