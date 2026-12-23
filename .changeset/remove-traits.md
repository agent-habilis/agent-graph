---
default: major
---

# Remove traits

The `agent-graph trait` commands, the `/graph-trait-run` skill, the `traits` key of a node, and the default `qa`, `repro`, `perf`, and `review` traits are gone. `plug` removes the `graph-trait-run` skill that an earlier version installed. An existing `.agent-graph/traits/` folder and a `traits:` line in a node are ignored: remove them when you want. A node text that runs `/graph-trait-run` needs an edit.
