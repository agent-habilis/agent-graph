---
name: graph-up
description: Start a graph in the current gossip. This agent is the founder. It takes one node of the graph, then offers each open place to one candidate, a free peer that is in the gossip at the start, through gossip tasks. A node with `count` n needs n peers at the start. A node with `count` "*" gets peers only when the user asks. A peer that joins later gets no offer. The graph lives in the gossip meta. Done when no offer is open. Use when the user says "/graph-up --squad-template <graph> [--node <node>] [--name <name>]", "graph up", or "start the <graph> graph".
allowed-tools: Bash(agent-graph:*), Bash(agent-gossip:*), Bash(hostname:*), Bash(mkdir:*), Bash(cp:*), Bash(tar:*)
---

# graph-up

A graph is a team of agents. The same graph is a folder on disk and, once it
runs in a gossip, an instance with a name. A node with a number as its `count`
(1 by default) needs that many peers at the start. A node with `count` `*` takes
any number of peers, also none, and gets peers only when the user asks. Later,
the user can add more with `/graph-node-invite`. All peers of one node have the
same node name. Their gossip nicknames tell them apart. This agent is the
**founder**. It is a peer of the graph too. It takes its own node first, then
offers each open place to one candidate: a free peer that is in the gossip when
the run starts. A peer that joins later is never offered any node. `up` is done
when no offer is open.

This skill runs in a session that is already in a gossip. It uses the
**Receive loop**, **Decisions**, **Event handling**, and **Task tracking**
sections of the gossip skill that joined the gossip. Obey them here too: keep
the bell armed, and track each task in the todo widget.

## Arguments

- `--squad-template <graph>`: the graph template, from `agent-graph graph
  list`.
- `--node <node>`: optional. The mermaid id of the node that this agent
  takes. With no `--node`, take the first node that `agent-graph graph nodes
  <graph>` prints.
- `--name <name>`: optional. The instance name of the graph. The default is
  a short hash, like a git short hash.

The user can also ask, in words, for peers in a `*` node: all, a number, or
nicknames. Hold that request, for each such node, as `$ASKED`. With no request
for a `*` node, it gets no offer.

If there is no `--squad-template`, print this line, then stop:

```text
graph · usage · /graph-up --squad-template <graph> [--node <node>] [--name <name>]
```

<!-- include path="../shared/gossip-session.md" -->

<!-- include path="../shared/graph-meta.md" -->

## Gate

1. Read and check the graph:

   ```bash
   agent-graph graph lint <graph>
   agent-graph graph list
   agent-graph graph nodes <graph>
   agent-graph graph hash <graph>
   ```

   If `lint` fails, show its lines, then stop. Hold the lines of
   `graph nodes` as `$NODES`.
   `model` is the model that the node prefers, or empty. Hold `<graph>` as
   `$GRAPH` and the hash as `$HASH`. The hash is the id of the graph
   between peers.

2. Hold the instance name as `$INSTANCE`:
   - `--name <name>` that is the `instance` of your own entry, or the title of
     its graph → your `instance`. This is a resume.
   - Else `--name <name>` → `<name>`.
   - Else a new short hash: `agent-graph name`.

   Check `$INSTANCE`, `$GRAPH`, and each node id per the **Graph meta**
   section.

3. Read the meta document, and look at your own entry, `document[$PUBKEY]`:
   - It has another `instance`: print this line, then stop.

     ```text
     graph · in graph <instance> · run /graph-leave first
     ```

   - It has `instance` `$INSTANCE`: this is a resume. Take `$GRAPH` and
     `$HASH` from your entry, not from the local graph, so that new offers
     carry the hash of the running graph. A resume reads no roster for
     candidates, and sends no new offer: drive the open offers per the
     **Drive** section, report each short node per the **Short nodes** section,
     also when no offer is open, then go to **Done**. Only if the user
     explicitly asks for new offers, hold the candidates per step 5, then go to
     **Offer the open places**.

4. If any live entry (key not in `absent`) other than yours has `instance`
   `$INSTANCE`, with any hash and with or without a `node`, print this line,
   then stop. Do the same for an entry of another instance with `title`
   `$INSTANCE`:

   ```text
   graph · exists · $INSTANCE · use /graph-node-invite from a peer
   ```

5. Hold the candidates: the peers that are in the gossip when this run of
   `/graph-up` starts. Read the roster once, and hold the `pubkey` of each row
   as `$CANDIDATES`:

   ```bash
   agent-gossip peers --gossip "$GOSSIP" --nickname "$NICKNAME"
   ```

   Offer a node only to a candidate. A peer that joins later is never offered
   any node, in this run or on a later batch. Do not add it to `$CANDIDATES`.

   `$CANDIDATES` and `$ASKED` are only in your context. If you no longer hold
   `$CANDIDATES` or `$ASKED`, for example after a context clear, send no new
   offer. Still drive the open offers to their end. Never read the roster again
   for candidates in the middle of a run: a late joiner would get an offer.

## Take your own node

1. Load your node. This prints the graph and the node into this session,
   and records them for the statusline:

   ```bash
   agent-graph graph node-up <graph>/<node> --name "$INSTANCE" --pid "$PPID"
   ```

2. Record your place in your meta entry:

   ```bash
   agent-gossip meta merge --gossip "$GOSSIP" --nickname "$NICKNAME" --merge '{"instance":"'"$INSTANCE"'","graph":"'"$GRAPH"'","hash":"'"$HASH"'","node":"<id>","title":null,"renamed_at":null,"joined_at":'"$(date +%s)"',"status":"busy"}'
   ```

   If the third column of your node in `$NODES` is `lead`, add
   `"leader":true` to the entry, so that the other peers find the peer that
   talks to the user.

3. Do the **Second founder check**.

4. From now on, act as your node, and obey its boundaries and the boundaries
   of the graph.

## Second founder check

Another peer can start the same graph at the same time, and meta arrives with
a delay. Do this check after your own merge, and again on each later batch,
before each new offer.

Read the meta document. If another live entry has `instance` `$INSTANCE` and no
`invited_by`, the smaller nickname (`.nickname`) keeps the graph. If the
nicknames are equal, the smaller key keeps it. If that is the other peer:

1. Cancel each open offer of yours with `--method CancelTask`.
2. Remove your place:

   ```bash
   agent-gossip meta merge --gossip "$GOSSIP" --nickname "$NICKNAME" --merge '{"instance":null,"leader":null,"graph":null,"hash":null,"node":null,"joined_at":null,"verified":null,"title":null,"renamed_at":null,"status":"idle"}'
   agent-graph graph node-down --pid "$PPID"
   ```

3. Print this line, then stop:

   ```text
   graph · taken · $INSTANCE · by <nickname>
   ```

## Offer the open places

Do the **Second founder check** first. A candidate is **left** for a node if it
is free, per the **Graph meta** section, and no offer of this run for that node
to it failed. For each offer, pick one candidate that is left. If the node has a
`model`, pick first one whose meta `model` contains it (case-insensitive, so
`fable` matches `claude-fable-5-1`). If no such candidate is left, pick any
candidate that is left. Send the offer per the **Node offer** section.

### Fixed-count nodes first

A node with a number as its `count` has `count` minus its filled places open
places, per the **Graph meta** section. Send one offer for each open place. Pick
a candidate that `$ASKED` does not name, if one is left.

### `*` nodes

Offer a `*` node only if the user asked for it, and only when no offer for a
fixed-count node is open: each fixed-count node is filled by peers, or has no
candidate left. An open offer does not fill a place here, because a declined
place still needs a candidate. Then:

- All: one offer to each candidate that is left after the fixed-count nodes.
- A number `n`: one offer to each of `n` candidates that are left.
- Nicknames: one offer to each named peer. If a named peer is not a candidate
  or is not free, print `graph · <peer> is not free`, and send it no offer. If
  two candidates share a named nickname, print `graph · <peer> is not unique`,
  and send no offer for that name.

A `*` node with no request gets no offer. A resume offers no `*` node, unless
the user asks again.

<!-- include path="../shared/node-offer.md" -->

<!-- include path="../shared/offer-drive.md" -->

After a `failed` or `task_timeout`:

- A place of a fixed-count node: offer it to another candidate that is left.
- An offer for a `*` node: print this line, and do not send the offer again:

  ```text
  graph · declined · $INSTANCE · <id> <peer>
  ```

## Short nodes

A node is short if it is a fixed-count node with open places, or a `*` node with
fewer peers than the number that the user asked for. When no offer is open, and
there is no more offer to send, print one line for each short node, also when
candidates are left:

```text
graph · short · $INSTANCE · <id> <filled> of <wanted>
```

`<wanted>` is the `count` of a fixed-count node. For a `*` node, it is the
number that the user asked for, the number of nicknames, or, for all, the number
of candidates that were offered the node.

Do not wait, and do not store the open places. The user adds peers with
`/graph-node-invite`.

## Done

When no offer is open, and there is no more offer to send:

1. Broadcast the roster, so that each peer can find the peers at the
   other end of its edges. Write `<id> -` for a node with no peer:

   ```bash
   agent-gossip a2a broadcast --gossip "$GOSSIP" --nickname "$NICKNAME" --text "graph $INSTANCE is up: <id> <peer> <peer>, <id> -, …"
   ```

2. Print this line last:

   ```text
   graph · up · $INSTANCE · <id> <peer> <peer> · <id> - · …
   ```
