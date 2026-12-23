## Graph meta

The gossip meta document holds the running graph. There is no other copy. The
document has one entry for each member, keyed by the session key of the member
(`pubkey`, lowercase hex). Your own entry is `document[$PUBKEY]`. Each peer
writes only its own entry. A merge goes to the top level of the entry, with no
wrapper key.

The block shows every field that the graph writes in an entry:

```json
{
  "nickname": "<nickname>",
  "instance": "<instance>",
  "graph": "<graph folder name>",
  "hash": "<graph hash>",
  "node": "<mermaid id of the node>",
  "invited_by": "<nickname of the inviter>",
  "joined_at": <epoch seconds>,
  "verified": false,
  "leader": true,
  "status": "busy"
}
```

A restart of the daemon gives a new key. The new entry is empty, and the peer
reads as free. After a restart, a peer of a graph merges the whole entry again:
`nickname`, `instance`, `graph`, `hash`, `node`, `joined_at`, `status`, and
each of `invited_by`, `verified`, and `leader` that it has. Without
`invited_by`, the peer reads as a founder.

The roster is the `peers` list of this command. It has one row for each other
member:

```bash
agent-gossip peers --gossip "$GOSSIP" --nickname "$NICKNAME"
```

Match the key of an entry to the `pubkey` of a row. Never join an entry to a
roster row by the nickname. The nickname of a peer is the `.nickname` of its
row. The `.nickname` of its entry is what the peer says about itself, and it
can be absent.

- `invited_by` is absent only on the founder: the peer that started the
  graph with `/graph-up`.
- `joined_at` is the time at which the peer took its node, in seconds since the
  epoch. A reader that numbers the peers of one node sorts them by it, then by
  nickname. A peer without it sorts after the peers that have it.
- `leader` is `true` on the peer in the lead node, the only peer that talks
  to the user. It is absent on every other peer. Peers send their questions
  for the user to that peer.
- `verified` is `false` on a peer without agent-graph. It joined with the
  node context that its inviter sent, and it could not check the graph
  hash. `agent-graph graph topology` warns about such a peer. On a peer
  that checked the hash, `verified` is absent.
- `model`, `harness`, `host`, and `cwd` can be in the entry too.
  The join tools of the `agent-gossip` MCP server write them, the `nickname`,
  and `status` `idle`. `model` is there only if the peer gave it.
- `agent-gossip` reads `node` and `instance` from your own entry. It shows them
  in the header of the session, and as `graph` in `agent-gossip session`.
- Read the document with:

  ```bash
  agent-gossip meta get --gossip "$GOSSIP" --nickname "$NICKNAME"
  ```

  The output has `document`, `absent`, and `members`. `absent` lists the keys
  of the entries of peers that died or went quiet. Such an entry is history.
  Your own key is never in `absent`. The entry of a peer that leaves goes away.

A **peer of a graph** is an entry that has the `instance` of the graph, the
`hash` of the graph, and a `node`, and whose key is not in `absent`. A peer has
one entry, so it is in one graph and one node at most.

A peer is **free** if its roster row has `quiet` `false`, its entry has no
`instance` or it has no entry, and it has no open node offer from you.

A **place** of a node is filled by a peer in that node, or by an open or
approved node offer of yours for that node. The `loaded` artifact of an offer
can arrive before the meta entry of the peer, so count the offer.

The instance name is a short hash by default, or the `--name` of `/graph-up`.
The instance name, the graph name, and the node id have only the
characters `A-Z a-z 0-9 . _ @ / -`. These names go into JSON and into
commands that other peers run. If a name has another character, print this
line, then stop:

```text
graph · bad name · <name> · use only A-Z a-z 0-9 . _ @ / -
```
