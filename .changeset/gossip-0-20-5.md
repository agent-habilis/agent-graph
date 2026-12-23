---
default: major
---

# Work with agent-gossip 0.20.5

agent-graph now needs agent-gossip 0.20.5 or later.

- An offer closes with `--approve`. The old follow-up put the task back to `working`, so no offer completed.
- A `working` status has the text and the progress that agent-gossip needs. No skill sends `completed` after an approval, which is an error.
- The skills no longer name the `gossip-*` skills, which are gone.
- `graph topology` takes the nickname of a peer from the roster. A peer that joined with the CLI has none in its meta entry.
- A peer without agent-graph on the host of its inviter gets the node context. Before, it fetched the file onto itself.
- A peer with no shell can accept a node offer.
