## 0.4.0 (2026-12-23)

### Breaking Changes

#### A node can take any number of peers

A node can have `count: "*"`: any number of peers, also none. A `*` node gets peers only when the user asks.

Incompatible changes:

- An older binary does not know the format. Its `graph lint` fails on a graph with a `*` node, and its `graph node-up` fails on that node, so a peer with it declines the offer. Only its `graph nodes` and `graph topology` go on, and show count 1. Upgrade every peer of a graph.
- The start of a graph offers places only to the peers that are in the gossip at that time. A peer that joins later is never invited on its own, to any node. The start no longer waits for more peers: it reports each short node, and you add peers with an invite.
- `agent-graph graph nodes` fails for a node that is not valid, where it printed count 1 before. `graph topology` warns with the reason.

#### An MCP server in place of the skills

`agent-graph mcp` serves the graphs to an agent as typed tools, and `plug` registers it with Claude Code, Codex, agy, Claude Desktop, pi, Cursor, and opencode. The `/graph-*` skills are gone. After an upgrade, the first `agent-graph` command registers the server with each agent that has the old skills, and removes them.

- The server runs `agent-gossip` for the session, so an agent starts a graph with one call. A peer takes a node with one call too: `graph_join` with the id of the offer.
- The files of a graph go to a peer through the shared state of the gossip, checked by their hash. No extra task and no file transfer is necessary.
- A peer without agent-graph has one way to join, with the agent-gossip tools.
- Each peer of a graph writes `role` in its meta entry, the text that `agent-gossip` shows in its header: `<node> in graph <title or instance>`.
- `up`, `invite`, `topology`, and `down` are MCP prompts. A harness that shows prompts has them as commands.
- `plug --path` and `unplug --path` are gone.
- A node offer of an older version is not compatible: upgrade each peer of the gossip.

### Features

#### Rename a running graph

The `graph_rename` tool changes the shown name of a running graph without
taking it down. The instance name stays the identity, and the meta entry of
each peer gets `title` and `renamed_at`. The new `graph node-rename` command
sets the name in the statusline file, and `graph topology` shows the title and
accepts it as `--name`.

### Fixes

#### Draw a graph whose name starts with a digit

`graph topology` left out every peer when the instance name started with a digit, as most default names do.

## 0.3.0 (2026-12-23)

### Breaking Changes

#### Work with agent-gossip 0.20.5

agent-graph now needs agent-gossip 0.20.5 or later.

- An offer closes with `--approve`. The old follow-up put the task back to `working`, so no offer completed.
- A `working` status has the text and the progress that agent-gossip needs. No skill sends `completed` after an approval, which is an error.
- The skills no longer name the `gossip-*` skills, which are gone.
- `graph topology` takes the nickname of a peer from the roster. A peer that joined with the CLI has none in its meta entry.
- A peer without agent-graph on the host of its inviter gets the node context. Before, it fetched the file onto itself.
- A peer with no shell can accept a node offer.

#### Remove traits

The `agent-graph trait` commands, the `/graph-trait-run` skill, the `traits` key of a node, and the default `qa`, `repro`, `perf`, and `review` traits are gone. `plug` removes the `graph-trait-run` skill that an earlier version installed. A node text that runs `/graph-trait-run` needs an edit.

## 0.2.0 (2026-10-22)

### Breaking Changes

#### Prefix every skill with graph-

The skills `/node-up`, `/node-down`, `/node-list`, `/node-invite`, and `/trait-run` are now `/graph-node-up`, `/graph-node-down`, `/graph-node-list`, `/graph-node-invite`, and `/graph-trait-run`. The old slash commands stop working.

Run `agent-graph plug` again after the upgrade. It removes the old skill folders and installs the new ones.

## 0.1.1 (2026-10-22)

### Features

#### Add the release system

This release is the first one cut by `knope`. It ships tarballs for Linux and macOS, and a Homebrew formula in `agent-habilis/tap`.
