## Graph meta

The gossip meta document holds the running graph. There is no other copy. The
document has one entry for each member, keyed by the session key of the member
(`pubkey`, lowercase hex). Your own entry is `document[$PUBKEY]`. Each peer
writes only its own entry. A merge goes to the top level of the entry, with no
wrapper key.

The block shows every field of an entry:

```json
{
  "instance": "<instance>",
  "graph": "<graph folder name>",
  "hash": "<graph hash>",
  "node": "<mermaid id of the node>",
  "invited_by": "<nickname of the inviter>",
  "joined_at": <epoch seconds>,
  "verified": false,
  "leader": true,
  "title": "<shown name>",
  "renamed_at": <epoch seconds>,
  "status": "busy"
}
```

A restart of the daemon gives a new key. The old entry stays in `absent` for
up to 1 hour, and the peer reads as free. The new entry is empty. After a
restart, a peer of a graph merges the whole entry again: `instance`, `graph`,
`hash`, `node`, `joined_at`, `status`, and each of `invited_by`, `verified`,
`leader` that it has, and `title` and `renamed_at`, null when the graph has
none. Without `invited_by`, the peer reads as a founder.

The nickname of a peer is the field `.nickname` of its entry, not its key. Two
peers can share a nickname. Never join an entry to a roster row by the
nickname: match the key of the entry to the `pubkey` of the row.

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
- `title` is the shown name of the graph, from `/graph-rename`. It is absent
  on a graph that was never renamed. The instance name stays the identity.
- `renamed_at` is the time of the rename that gave the `title`.
- `nickname`, `model`, `harness`, `host`, and `cwd` are in the entry too. The
  gossip skill writes them when the peer joins.
- Read the document with:

  ```bash
  agent-gossip meta get --gossip "$GOSSIP" --nickname "$NICKNAME"
  ```

  The output has `document` and `absent`. `absent` lists the keys of the
  entries of peers that left or died. Such an entry is history. Your own key
  is never in `absent`.

A **peer of a graph** is an entry that has the `instance` of the graph, the
`hash` of the graph, and a `node`, and whose key is not in `absent`. A peer has
one entry, so it is in one graph and one node at most.

A peer is **free** if its entry has no `instance`, its key is not in `absent`,
and it has no open node offer from you.

A **place** of a node is filled by a peer in that node, or by an open or
approved node offer of yours for that node. The `loaded` artifact of an offer
can arrive before the meta entry of the peer, so count the offer.

The **title of the graph** is the `title` of the live peer of the graph with
the largest `renamed_at`, then the title that sorts first. Only a peer counts:
an entry with a node and the hash of the graph. With no such peer, the graph
shows its instance name.

A title counts only if it passes the name check below, and its `renamed_at` is
a whole number: digits only, at most 10, and not more than 86400 above
`date +%s`. Else that entry has no title. Another peer wrote these values, so
check both before you put either into a command or an offer. Check the
nickname of another peer the same way before it goes into a command.

Every merge that puts a peer into a graph writes `title` and `renamed_at`, so
that a title of an earlier graph cannot stay in the entry. Write `title` and
`renamed_at` as null when the graph has none.

A name that the user gives for a running graph, as in `--name`, means the
instance of that name. If there is none, it means the one instance with that
title. If two or more instances have that title, print this line, then stop:

```text
graph · ambiguous · <name> · give the instance: <instance> <instance>
```

`agent-graph graph node-up` always gets the instance name, never the title. If
your entry has a `title` after that, show it again:

```bash
agent-graph graph node-rename --pid "$PPID" --name '<title>'
```

The instance name is a short hash by default, or the `--name` of `/graph-up`.
The instance name, the graph name, and the node id have only the
characters `A-Z a-z 0-9 . _ @ / -`. These names go into JSON and into
commands that other peers run. If a name has another character, print this
line, then stop. A title also starts with a letter or a digit:

```text
graph · bad name · <name> · use only A-Z a-z 0-9 . _ @ / -
```
