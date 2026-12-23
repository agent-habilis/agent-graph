---
default: major
---

# A node can take any number of peers

A node can have `count: "*"`: any number of peers, also none. A `*` node gets peers only when the user asks.

Incompatible changes:

- An older binary does not know the format. Its `graph lint` fails on a graph with a `*` node, and its `graph node-up` fails on that node, so a peer with it declines the offer. Only its `graph nodes` and `graph topology` go on, and show count 1. Upgrade every peer of a graph.
- The start of a graph offers places only to the peers that are in the gossip at that time. A peer that joins later is never invited on its own, to any node. The start no longer waits for more peers: it reports each short node, and you add peers with an invite.
- `agent-graph graph nodes` fails for a node that is not valid, where it printed count 1 before. `graph topology` warns with the reason.
