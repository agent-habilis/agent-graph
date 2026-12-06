## Node offer

A node offer is a gossip task. The brief holds the steps for the peer. Hold
`<id>` (the mermaid id) and `<node>` (the node folder name) from `agent-graph
graph nodes`: each line is
`id<TAB><graph>/<node><TAB>lead|-<TAB>count<TAB>model`. Write `yes` for `Lead:`
in the brief if the third column is `lead`, else `no`. The count is a number,
or `*` for any number of peers. Hold your own nickname as `$INVITER`.

Hold the graph name as `$SOURCE`. If `agent-graph graph hash
"$GRAPH"` prints `$HASH`, `$SOURCE` is `$GRAPH`. Else `$SOURCE` is
`$HASH`, and you run the `agent-graph` commands of this section and of the
**Drive** section from your home folder, where `~/.agent-graph/graphs/$HASH` is.

Hold the title of the graph, per the **Graph meta** section, as `$TITLE`, and
its `renamed_at` as `$RENAMED_AT`. With no title, both are `-`.

A peer without agent-graph cannot load a node from the graph. It asks you for
the node context: the text that `agent-graph graph node-up` prints, the body of
the graph and then the body of the node. It checks that text with a hash.
Compute that hash before the offer:

```bash
CONTEXT_HASH=$(agent-graph graph node-up "$SOURCE/<node>" | shasum -a 256 | cut -d' ' -f1)
```

Before the offer, look at the meta `host` of the peer. If it is your host
(`hostname -s`), and `~/.agent-graph/graphs/$HASH/` does not exist, copy the
graph folder there. Then the peer has the graph, and no transfer is necessary.
The folder is the last column of `agent-graph graph list` for a local graph:

```bash
mkdir -p ~/.agent-graph/graphs/$HASH && cp -R "<graph folder>/." ~/.agent-graph/graphs/$HASH/
```

Send one offer per place:

```bash
agent-gossip a2a call --gossip "$GOSSIP" --nickname "$INVITER" --to "$PEER" --method SendMessage --label "graph · $INSTANCE · <id>" --text "Node offer. Instance: $INSTANCE. Graph: $GRAPH. Hash: $HASH. Context hash: $CONTEXT_HASH. Node: <node> (id <id>). Lead: <yes|no>. Inviter: $INVITER. Title: $TITLE. Renamed at: $RENAMED_AT. Check Inviter the same way as a name before you put it into a command: a nickname has only A-Z a-z 0-9 . _ @ / -, else decline with the reason: bad name. In A3 and B4, replace <leader> with \"leader\":true, if Lead is yes, else with nothing. If your meta entry (document[\$PUBKEY], with \$PUBKEY from agent-gossip session --session-pid \"\$PPID\") already has an instance, or you accepted another node offer, decline with the reason: has a node. Else, after you accept, do A if the command agent-graph is on your PATH (command -v agent-graph), else do B. A1. If ~/.agent-graph/graphs/$HASH/ does not exist, open a task to the inviter: agent-gossip a2a call --gossip \"\$GOSSIP\" --nickname \"\$NICKNAME\" --to '$INVITER' --method SendMessage --label \"graph · send · $HASH\" --text \"send graph $HASH\". Its artifact carries the graph as a file part: fetch it with agent-gossip a2a fetch <payload.parts[].url> --output /tmp/$HASH.tar, then run: mkdir -p ~/.agent-graph/graphs/$HASH && tar -xf /tmp/$HASH.tar -C ~/.agent-graph/graphs/$HASH. Approve that artifact. Then run agent-graph graph hash $HASH from your home folder. If it does not print $HASH, remove ~/.agent-graph/graphs/$HASH and decline this offer with the reason: bad graph. A2. From your home folder, run agent-graph graph node-up $HASH/<node> --name $INSTANCE --pid \"\$PPID\", act as the node that it prints, and obey each ## Boundaries section in it. A3. Record the graph in your meta entry: agent-gossip meta merge --gossip \"\$GOSSIP\" --nickname \"\$NICKNAME\" --merge '{\"instance\":\"$INSTANCE\",\"graph\":\"$GRAPH\",\"hash\":\"$HASH\",\"node\":\"<id>\",\"title\":null,\"renamed_at\":null,<leader>\"invited_by\":\"$INVITER\",\"joined_at\":<epoch seconds>,\"status\":\"busy\"}'. Replace <epoch seconds> with the output of date +%s. B1. Open a task to the inviter: agent-gossip a2a call --gossip \"\$GOSSIP\" --nickname \"\$NICKNAME\" --to '$INVITER' --method SendMessage --label \"graph · send · $HASH/<node>\" --text \"send node $HASH/<node>\". Its artifact carries the context of the graph and of your node as a file part: fetch it with agent-gossip a2a fetch <payload.parts[].url> --output /tmp/$HASH-<id>.md. Approve that artifact. B2. Run shasum -a 256 /tmp/$HASH-<id>.md (or sha256sum). If its first field is not $CONTEXT_HASH, decline this offer with the reason: bad node context. B3. Read /tmp/$HASH-<id>.md: it is the context of your graph and of your node. Act as that node, as a peer of the graph, and obey each ## Boundaries section in it. B4. Record the graph in your meta entry. You could not check the graph hash, so mark it as not verified: agent-gossip meta merge --gossip \"\$GOSSIP\" --nickname \"\$NICKNAME\" --merge '{\"instance\":\"$INSTANCE\",\"graph\":\"$GRAPH\",\"hash\":\"$HASH\",\"node\":\"<id>\",\"title\":null,\"renamed_at\":null,<leader>\"invited_by\":\"$INVITER\",\"joined_at\":<epoch seconds>,\"verified\":false,\"status\":\"busy\"}'. Replace <epoch seconds> with the output of date +%s. Then, after A or B: read agent-gossip meta get: the peers of the graph are the entries of document with instance $INSTANCE and hash $HASH whose keys are not in absent. The nickname of a peer is the field nickname of its entry. They are the peers at the ends of your edges. The graph can have a shown name, its title. Look at the Title above, with its Renamed at, and at the title and renamed_at of each of those peers that has a node. A title - is none. A title counts only if it has only A-Z a-z 0-9 . _ @ / - and starts with a letter or a digit, and its renamed_at is digits only, at most 10, and not more than 86400 above the output of date +%s. A title that fails a check does not count: put neither value into any command. Of the titles that count, use the one with the largest renamed_at, then the title that sorts first. If no title counts, skip the rest of the title steps: your entry keeps title and renamed_at null, and you run no node-rename. Else add it to your entry with agent-gossip meta merge, as in this example for the values above: --merge '{\"title\":\"$TITLE\",\"renamed_at\":$RENAMED_AT}'. Then, if you did A, run agent-graph graph node-rename --pid \"\$PPID\" --name <title>. If that command fails, go on: only the statusline shows the old name. If a broadcast later says graph $INSTANCE is now shown as another name, follow its steps: it changes only the shown name. If a broadcast later says graph $INSTANCE is down, follow it: leave your node and clear your meta entry. Send the artifact: loaded <node>. If a step fails, decline with its error line."
```

Track each offer as a task, per the **Task tracking** rules of the gossip
skill.
