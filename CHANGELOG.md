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
