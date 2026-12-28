# agent-graph

A node is one position that an agent can take. Its text goes into the context of the agent and changes how the agent behaves.
A graph is a team of agents: its own nodes, and the edges, the named relationships between them.
A graph runs in a gossip as an instance, named by a short hash like `a3f9c1d` or by `--name`, and each agent in a node of it is a peer of the graph.
A standalone node lives outside of any graph. It is self-contained and points at no other node.
`agent-graph` finds graphs and standalone nodes on disk, checks them, prints them, and draws running graphs.

## Install

With Homebrew:

```sh
brew install agent-habilis/tap/agent-graph
agent-graph plug
```

Or from source:

```sh
cargo install --git https://github.com/agent-habilis/agent-graph
agent-graph plug
```

Running a graph needs [agent-gossip](https://github.com/agent-habilis/agent-gossip) 0.20.5 or later.
`plug` registers the MCP server with each agent on this machine. Start a new agent session after it. See [MCP server](#mcp-server).

## Layout

```
.agent-graph/
  graphs/
    squad1/
      index.md      # the graph: mermaid block, boundaries, edges
      shared/       # optional files that the nodes can include
      nodes/
        worker/
          index.md  # the node "squad1/worker"
          tone.md   # printed only if index.md includes it
  nodes/
    worker/
      index.md      # the standalone node "worker"
```

Each graph folder and each node folder is an [OKF](https://cloud.google.com/blog/products/data-analytics/how-the-open-knowledge-format-can-improve-data-sharing) bundle.
A graph folder is self-contained: it holds its nodes, so you can share the graph as one folder. A node of a graph has the name `<graph>/<node>`, for example `squad1/worker`.
A standalone node folder is self-contained too. It has a bare name, for example `worker`. It is not the same node as `squad1/worker`.
The two kinds have separate commands: `agent-graph graph …` for graphs and their nodes, `agent-graph node …` for standalone nodes.

A graph `index.md` starts with this frontmatter:

```yaml
---
type: Graph                 # required
description: One leader, two workers, and one advisor per git branch.   # required
scope: branch               # required: branch or project
title: Default graph        # optional, the graph name on the statusline
icon: 󰡉                     # optional, one Nerd Font glyph for the statusline
---
```

In the mermaid block, the node that talks to the user or to other graphs has the class `lead` (`leader(("leader")):::lead`). Each subgraph has exactly one lead. The other nodes need no class.

A node `index.md` starts with this frontmatter:

```yaml
---
type: Node                  # required
description: Challenge plans and point out risks.   # required, one line
title: Advisor              # optional
tags: [review, go]          # optional, inline list only
icon: 󰌵                     # optional, one Nerd Font glyph for the statusline
count: 2                    # optional, in a graph: the number of peers in this node (default 1), or "*" for any number
model: fable                # optional, the model the node prefers; the node is offered to a matching peer first
---
```

All peers of one node have the same node name. Their gossip nicknames tell them apart.

## Peer counts

`count` is a whole number of 1 or more, or `"*"` for any number of peers, also none.
Write the star with quotes (`count: "*"` or `count: '*'`): a bare `*` is not valid YAML, and the node is not valid.
The lead node must have `count` 1.

- `graph_up` offers places only to the peers that are in the gossip when it runs. A peer that joins later is never invited on its own, to any node.
- If there are not enough peers, the report names each short node, and nothing waits.
- A `"*"` node gets peers only when you ask for them, with `graph_invite`.
- Add a peer to any node later with `graph_invite` too.

Every peer of a graph needs a version of `agent-graph` that knows `"*"`.
An older binary fails `graph lint` on a graph with such a node, and `graph node-up` on the node, so a peer with it declines the offer. Only its `graph nodes` and `graph topology` go on, and show count 1.

## Renaming a running graph

The instance name of a running graph is its identity, and it does not change.
The `graph_rename` tool gives the graph a title: the name that the statusline and `graph topology` show.
It runs only when the user asks, and any peer of the graph can run it.
It broadcasts the title, and each peer takes it with `graph_advance`. `graph_topology` warns about a peer that does not show it: rename again to the same title to repeat the broadcast.

- A title has only `A-Z a-z 0-9 . _ @ / -`, starts with a letter or a digit, and is not the name or title of another graph in the gossip.
- Where a tool or `graph topology` takes the name of a running graph, it takes the title too. An instance name wins over a title. A title of two graphs is an error.
- A peer without agent-graph takes the title, but it has no statusline record to change.

## Discovery

`agent-graph` reads `.agent-graph/graphs/` and `.agent-graph/nodes/` in the current directory and in each parent directory, up to `/`.
If two directories have a graph with the same name, the graph nearer to the current directory wins, with all its nodes. The same goes for standalone nodes.

## Commands

```sh
agent-graph graph list                     # name<TAB>description<TAB>scope<TAB>path
agent-graph graph get squad1               # the body of the graph, with includes expanded
agent-graph graph nodes squad1             # id<TAB><graph>/<node><TAB>lead|-<TAB>count<TAB>model; count is a number or *
agent-graph graph lint [squad1]            # path:line: reason, for each error
agent-graph graph hash squad1              # SHA-256 of the graph folder: the graph id between peers
agent-graph graph init [<dir>]             # write the default graphs and nodes into <dir>/.agent-graph/
agent-graph graph node-up squad1/worker    # the body of the graph, then the body of the node
agent-graph graph node-up squad1/worker --pid N  # also write /tmp/agent-graph/N.json for the statusline
agent-graph graph node-down --pid N        # remove /tmp/agent-graph/N.json
agent-graph graph node-rename --pid N --name T # set the shown name; fails with no state file
agent-graph graph topology [--name N] --meta F --peers F --me KEY   # draw the running graph from gossip meta JSON; --mermaid for the source
agent-graph node list                      # standalone nodes: name<TAB>description<TAB>tags<TAB>path
agent-graph node list --tag '^go$'         # only nodes with a tag that matches the regex
agent-graph node up worker                 # the body of the standalone node
agent-graph node up worker --name N --pid N  # name it; the default is a short hash
agent-graph node up worker --pid N         # also write /tmp/agent-graph/N.json for the statusline
agent-graph node down --pid N              # remove /tmp/agent-graph/N.json
agent-graph name                           # a new short hash, the default name of a running graph or node
agent-graph mcp                            # serve MCP over stdio; --instructions prints what it tells the agent
agent-graph plug [--agent A]               # register the MCP server with each detected agent
agent-graph unplug [--agent A]             # take it out of each agent
```

If a graph or node is not valid, `list` writes a warning to stderr and skips it.
`graph nodes` fails and names the node if a node of the graph is not valid.
The `--tag` regex is not anchored, so `go` also matches `mongo`.

## Defaults

`agent-graph graph init` writes the files in [`defaults/`](crates/agent-graph/defaults/) into `.agent-graph/`: the `squad1` and `squad2` graphs, each with its `leader`, `worker`, and `advisor` nodes (`squad1` runs opus, sonnet, and fable; `squad2` runs sonnet, haiku, and opus), the `pair` graph with one `worker` (the lead) and one `advisor`, and the standalone `worker` and `advisor` nodes.
The build puts these files into the binary, so a user needs only the binary.
If `.agent-graph` exists, `init` writes nothing and exits 0.

## Examples

[`examples/graphs/`](examples/graphs/) has larger graphs. `init` does not write them. Copy one into `.agent-graph/graphs/`, then change it for your project.

- `tribe`: one `director` and three squads, each in its own worktree, with `scope: project`. The `core` squad has an `engineer` (the lead) and a `core-dev`. The `ui` squad has a `designer` (the lead), a `ui-dev`, and a `ui-checker`. The `lab` squad has a `scientist` (the lead) and two `runner` peers. The user talks only to the director, and the director talks only to the leads. The common rules are in `shared/rules.md`: folder owners, a merge queue, the approval of the user, and three review rounds at most. It fits an app with a UI and a part that measures or experiments. Replace the folder table with your folders, and remove a squad that you do not need.

  The leads list the `review` and `qa` traits, which `graph init` writes. If `.agent-graph/` exists already, `init` writes nothing, so copy the traits from [`defaults/traits/`](crates/agent-graph/defaults/traits/).
  To start it, make the three worktrees, and open 9 sessions in one gossip: one in the main clone, one for each runner, and the others in the worktree of their squad. Then run `/graph-up tribe director` in the session of the main clone.

## Includes

In `index.md`, a line that contains only `@<path>` is replaced with the body of that file, without its frontmatter.

- The path is relative to the file that contains the include.
- Included files can include other files. A cycle is an error.
- The path must stay inside the graph folder, or inside the folder of a standalone node.
- The CLI ignores `@` lines inside fenced code blocks.

## Statusline

`graph node-up --pid <pid>` writes the graph, the node, and their icons (and the `name` of the running graph, when `--name` is given) to `/tmp/agent-graph/<pid>.json`:

```json
{"graph":"squad1","graph_icon":"󰡉","node":"worker","node_icon":"󱌢","pid":123}
```

`node up --pid <pid>` writes a standalone node, so the file has no `graph` key but a `name`, from `--name` or a new short hash:

```json
{"name":"a3f9c1d","node":"worker","node_icon":"󱌢","pid":123}
```

After `graph node-rename`, `name` is the title and `instance` holds the instance name. A later `graph node-up` with that instance name keeps the title.

`pid` is the Claude Code process. A statusline script gets the same pid as its parent process.
The `graph` key is the `title` of the graph, or its folder name when it has no title.
A graph or node without an `icon` has no icon key.

## MCP server

`agent-graph mcp` is the interface for agents. `plug` registers it with Claude Code, Codex, agy, Claude Desktop, pi, Cursor, and opencode, and skips an agent that is not on the machine.
Run `plug` once. An upgrade needs no command.
An older version could write skills into a folder of your choice with `plug --path`: nothing finds that folder now, so remove it yourself.

| Tool | What it does |
|---|---|
| `graph_list`, `graph_show`, `graph_lint` | Find, read, and check graphs and standalone nodes. |
| `graph_init` | Write the starter `.agent-graph/` folder. |
| `graph_up` | Start a graph: take one node, and offer each open place to a free peer that is in the gossip. |
| `graph_join` | Take the node of an offer, by the id of its gossip task. |
| `graph_advance` | Approve the peers that took their node, and offer a declined place to another peer. |
| `graph_invite` | Offer a node to one more peer. |
| `graph_rename` | Change the shown name of the running graph. |
| `graph_topology` | Draw the running graph. |
| `graph_leave`, `graph_down` | Leave the graph, or stop it for every peer. |
| `node_up`, `node_down` | Take or leave a standalone node. |

`up`, `invite`, `topology`, and `down` are also MCP prompts, so a harness that shows prompts has them as commands.

The server keeps nothing between two calls. The gossip holds a running graph:

- **Meta**: each peer writes its `instance`, `graph`, `hash`, and `node` into its own entry.
- **Tasks**: a node offer is a gossip task with the label `graph · <instance> · <node id>`.
- **State**: the files of the graph are in the state of the inviter while an offer is open. A peer that does not have the graph takes them from there, checks them against the hash, and keeps them in `~/.agent-graph/graphs/<hash>/`.

The server finds its gossip through the agent process that started it, and it runs the `agent-gossip` CLI. A peer without agent-graph can join too: the offer tells it how to do it with the agent-gossip tools. `graph_topology` marks such a peer as not verified.

## Exit codes

- `0`: success.
- `1`: error. For example, the node is not found, an include is not valid, the regex is not valid, or `graph lint` found errors.

## Development

All development commands go through `cargo task <name>`.
`cargo task` with no argument lists the tasks.

| Task | What it does |
|---|---|
| `test` | `cargo test --workspace --no-fail-fast` |
| `ci` | The full gate: `fmt --check`, clippy, tests |
| `lint` | `cargo clippy --workspace --all-targets -- -D warnings` |
| `fmt` | `cargo fmt --all` |
| `coverage` | `cargo llvm-cov`, installed on demand |
| `run` | `cargo run --` with the rest forwarded (`cargo task run node list`) |
| `install` | `cargo install --path crates/agent-graph --force --locked` |
| `release` | Builds the release binary |
| `clean` | `cargo clean` plus the llvm-cov target dir |

### Releasing

A change file declares a release, and a merge to `main` cuts it. `knope` (`knope.toml`) does the versioning. Nothing publishes to crates.io.

1. In the feature PR, add a change file with `knope document-change`, or write `.changeset/<summary>.md` by hand:

   ```md
   ---
   default: patch
   ---

   # Add the foo command
   ```

   The key is `default`, not the package name. A named package makes knope tag `agent-graph/v<version>`, and the `v*` trigger of `release.yml` never sees that tag.
   Commit messages do not count. While the version is `0.x`, `major` gives `0.2.0`, and `minor` and `patch` both give `0.1.1`.
2. Merge the PR. If `main` has change files, `.github/workflows/auto-release.yml` runs `knope release`. It commits the bump as `chore: release <version>`, pushes it to `main`, and creates the tag and the GitHub Release.
   The push uses the release GitHub App (secrets `RELEASE_APP_ID` and `RELEASE_APP_PRIVATE_KEY`). The App is a bypass actor on the ruleset of `main`.
3. `auto-release.yml` calls `release.yml`. It builds the binaries for 4 targets, attaches the tarballs and their sha256 files to the release, and updates `Formula/agent-graph.rb` in `agent-habilis/homebrew-tap`. The formula lives only in the tap.

If the bump reaches `main` but the release step fails, the next run finds no change files and no tag, and runs `knope publish`. To retry by hand, start `auto-release.yml` with **Run workflow**.
