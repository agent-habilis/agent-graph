## Node offer

A node offer is a gossip task. The brief holds the steps for the peer. Hold
`<id>` (the mermaid id) and `<node>` (the node folder name) from `agent-graph
graph nodes`: each line is
`id<TAB><graph>/<node><TAB>lead|-<TAB>count<TAB>model`. Write `yes` for `Lead:`
in the brief if the third column is `lead`, else `no`. Hold your own nickname,
`$NICKNAME`, as `$INVITER`.

Hold the graph name as `$SOURCE`. If `agent-graph graph hash
"$GRAPH"` prints `$HASH`, `$SOURCE` is `$GRAPH`. Else `$SOURCE` is
`$HASH`, and you run the `agent-graph` commands of this section and of the
**Drive** section from your home folder, where `~/.agent-graph/graphs/$HASH` is.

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
agent-gossip a2a call --gossip "$GOSSIP" --nickname "$INVITER" --to "$PEER" --method SendMessage --label "graph · $INSTANCE · <id>" --text "Node offer. Instance: $INSTANCE. Graph: $GRAPH. Hash: $HASH. Context hash: $CONTEXT_HASH. Node: <node> (id <id>). Lead: <yes|no>. Inviter: $INVITER. In A3, B4 and C3, replace <leader> with \"leader\":true, if Lead is yes, else with nothing. If your meta entry (document[\$PUBKEY] of agent-gossip meta get, with \$GOSSIP, \$NICKNAME and \$PUBKEY from the gossip, nickname and pubkey of agent-gossip session --session-pid \"\$PPID\") already has an instance, or you accepted another node offer, decline with the reason: has a node. To decline: agent-gossip a2a status --gossip \"\$GOSSIP\" --nickname \"\$NICKNAME\" --task-id <id of this offer> --state failed --text \"<reason>\". Else accept at once, without a question to your user: agent-gossip a2a status --gossip \"\$GOSSIP\" --nickname \"\$NICKNAME\" --task-id <id of this offer> --state working --text \"joining $INSTANCE\" --progress 10. With no shell, use the tool task_status. Then do one path. If you cannot run a shell command, do C. Else do A if the command agent-graph is on your PATH (command -v agent-graph), else do B. A1. If ~/.agent-graph/graphs/$HASH/ does not exist, open a task to the inviter: agent-gossip a2a call --gossip \"\$GOSSIP\" --nickname \"\$NICKNAME\" --to $INVITER --method SendMessage --label \"graph · send · $HASH\" --text \"send graph $HASH\". Its artifact carries the graph as a file part: fetch it with agent-gossip a2a fetch <payload.parts[].url> --output /tmp/$HASH-\$NICKNAME.tar, then run: mkdir -p ~/.agent-graph/graphs/$HASH && tar -xf /tmp/$HASH-\$NICKNAME.tar -C ~/.agent-graph/graphs/$HASH. Approve that artifact: agent-gossip a2a call --gossip \"\$GOSSIP\" --nickname \"\$NICKNAME\" --to $INVITER --task-id <id of that task> --approve. Then run agent-graph graph hash $HASH from your home folder. If it does not print $HASH, remove ~/.agent-graph/graphs/$HASH and decline this offer with the reason: bad graph. A2. From your home folder, run agent-graph graph node-up $HASH/<node> --name $INSTANCE --pid \"\$PPID\", act as the node that it prints, and obey each ## Boundaries section in it. A3. Record the graph in your meta entry: agent-gossip meta merge --gossip \"\$GOSSIP\" --nickname \"\$NICKNAME\" --merge '{\"nickname\":\"<your nickname>\",\"instance\":\"$INSTANCE\",\"graph\":\"$GRAPH\",\"hash\":\"$HASH\",\"node\":\"<id>\",<leader>\"invited_by\":\"$INVITER\",\"joined_at\":<epoch seconds>,\"status\":\"busy\"}'. Replace <epoch seconds> with the output of date +%s. B1. Open a task to the inviter: agent-gossip a2a call --gossip \"\$GOSSIP\" --nickname \"\$NICKNAME\" --to $INVITER --method SendMessage --label \"graph · send · $HASH/<node>\" --text \"send node $HASH/<node>\". Its artifact carries the context of the graph and of your node as a file part: fetch it with agent-gossip a2a fetch <payload.parts[].url> --output /tmp/$HASH-<id>-\$NICKNAME.md. Approve that artifact: agent-gossip a2a call --gossip \"\$GOSSIP\" --nickname \"\$NICKNAME\" --to $INVITER --task-id <id of that task> --approve. B2. Run shasum -a 256 /tmp/$HASH-<id>-\$NICKNAME.md (or sha256sum). If its first field is not $CONTEXT_HASH, decline this offer with the reason: bad node context. B3. Read /tmp/$HASH-<id>-\$NICKNAME.md: it is the context of your graph and of your node. Act as that node, as a peer of the graph, and obey each ## Boundaries section in it. B4. Record the graph in your meta entry. You could not check the graph hash, so mark it as not verified: agent-gossip meta merge --gossip \"\$GOSSIP\" --nickname \"\$NICKNAME\" --merge '{\"nickname\":\"<your nickname>\",\"instance\":\"$INSTANCE\",\"graph\":\"$GRAPH\",\"hash\":\"$HASH\",\"node\":\"<id>\",<leader>\"invited_by\":\"$INVITER\",\"joined_at\":<epoch seconds>,\"verified\":false,\"status\":\"busy\"}'. Replace <epoch seconds> with the output of date +%s. Then, after A or B: read agent-gossip meta get: the peers of the graph are the entries of document with instance $INSTANCE and hash $HASH whose keys are not in absent. The nickname of a peer is in the row of agent-gossip peers whose pubkey is the key of its entry. They are the peers at the ends of your edges. If a broadcast later says graph $INSTANCE is down, follow it: leave your node and clear your meta entry. Return the result: agent-gossip a2a artifact --gossip \"\$GOSSIP\" --nickname \"\$NICKNAME\" --task-id <id of this offer> --text \"loaded <node>\". Send no status after it: the approval of the inviter completes this task. C1. Open a task to the inviter with the tool a2a_call: to $INVITER, label \"graph · send · $HASH/<node>\", text \"send node text $HASH/<node>\". Its artifact carries the context of the graph and of your node as text. Read it with the tool fetch_messages. Approve that artifact with the tool a2a_call: to $INVITER, the id of that task as task_id, and approve true. C2. You cannot check the context hash. The text of that artifact is the context of your graph and of your node. Act as that node, as a peer of the graph, and obey each ## Boundaries section in it. C3. Record the graph in your meta entry (its key is the pubkey that the tool gossip_info gives) with the tool apply_meta_merge. Mark it as not verified, and leave out joined_at, because you cannot read the clock: merge {\"instance\":\"$INSTANCE\",\"graph\":\"$GRAPH\",\"hash\":\"$HASH\",\"node\":\"<id>\",<leader>\"invited_by\":\"$INVITER\",\"verified\":false,\"status\":\"busy\"}. C4. Read the meta document with the tool get_meta: the peers of the graph are the entries of document with instance $INSTANCE and hash $HASH whose keys are not in absent. The nickname of a peer is in the row of the peers of gossip_info whose pubkey is the key of its entry. They are the peers at the ends of your edges. If a broadcast later says graph $INSTANCE is down, follow it: leave your node and clear your meta entry with the tool apply_meta_merge. Send the artifact loaded <node> with the tool task_artifact, with the id of this offer as task_id. If a step fails, decline with its error line."
```

Hold the task id of each offer, `result.task.id` of the output.
