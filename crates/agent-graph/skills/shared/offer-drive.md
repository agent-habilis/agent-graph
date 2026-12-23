## Drive

Handle each task event per the **Gossip tasks** section, with these rules for
node offers:

- **A task brief `send graph <hash>`:** if `<hash>` is `$HASH` and the peer has
  an open offer of yours, the task serves your offer. Accept it at once. Else
  decline it with the reason: no offer for this graph. Pack the graph folder
  and send it as the result. The folder is the last column of `agent-graph
  graph list` for a local graph, or `~/.agent-graph/graphs/$HASH` for a
  received graph:

  ```bash
  agent-gossip a2a status --gossip "$GOSSIP" --nickname "$NICKNAME" --task-id "<task id>" --state working --text "packing the reply" --progress 50
  COPYFILE_DISABLE=1 tar -cf /tmp/$HASH.tar -C "<graph folder>" .
  agent-gossip a2a artifact --gossip "$GOSSIP" --nickname "$NICKNAME" --task-id "<task id>" --file /tmp/$HASH.tar --text "graph $HASH"
  ```

  The approval of the peer completes that task. Send nothing more.
- **A task brief `send node <hash>/<node>`:** a peer without agent-graph asks
  for the context of the graph and of its node. If `<hash>` is `$HASH` and the
  peer has an open offer of yours for `<node>`, accept it at once. Else decline
  it with the reason: no offer for this node. Send the text that `agent-graph
  graph node-up` prints. Its SHA-256 is the `$CONTEXT_HASH` of your offer:

  ```bash
  agent-gossip a2a status --gossip "$GOSSIP" --nickname "$NICKNAME" --task-id "<task id>" --state working --text "packing the reply" --progress 50
  agent-graph graph node-up "$SOURCE/<node>" > /tmp/$HASH-<node>.md
  agent-gossip a2a artifact --gossip "$GOSSIP" --nickname "$NICKNAME" --task-id "<task id>" --file /tmp/$HASH-<node>.md --text "node $HASH/<node>"
  ```

  The approval of the peer completes that task. Send nothing more.
- **A task brief `send node text <hash>/<node>`:** a peer with no shell asks for
  the same context as text, because it cannot fetch a file. Check it as for
  `send node`, and decline with the same reason. Send the text that
  `agent-graph graph node-up` prints as the text of the artifact:

  ```bash
  agent-gossip a2a status --gossip "$GOSSIP" --nickname "$NICKNAME" --task-id "<task id>" --state working --text "packing the reply" --progress 50
  agent-gossip a2a artifact --gossip "$GOSSIP" --nickname "$NICKNAME" --task-id "<task id>" --text "$(agent-graph graph node-up "$SOURCE/<node>")"
  ```

  The approval of the peer completes that task. Send nothing more.
- **Artifact `loaded <node>`:** read the meta document. The entry of the peer
  must have your `$INSTANCE`, `$HASH`, and the node id of the offer. It can
  arrive a few seconds after the artifact, so read again before you say that it
  is wrong. If it is right, approve the artifact with `--approve`. Else send a
  follow-up without `--approve` that names the wrong field. Write nothing in
  meta.
- **`task_overdue`:** send one follow-up that asks for a check-in. When the
  event has `last_nudge`, tell the user.
- **`failed`, `rejected`, `canceled`, or `task_timeout`:** the place is open
  again.
