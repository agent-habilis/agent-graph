## Gossip tasks

The instructions of the `agent-gossip` MCP server say how messages reach you
and how a task moves. Obey them here too, and stay reachable until this skill
is done. If a join tool gave you a `bell_command`, keep it armed.

- **Accept** a task with a status that has a text and a progress:

  ```bash
  agent-gossip a2a status --gossip "$GOSSIP" --nickname "$NICKNAME" --task-id "<task id>" --state working --text "<what you do>" --progress 10
  ```

- **Decline** it with `--state failed --text "<reason>"`.
- **Return** the result with `agent-gossip a2a artifact`. Send no status after
  it. The approval of the other peer completes the task for you.
- **Approve** a result of a task that you opened:

  ```bash
  agent-gossip a2a call --gossip "$GOSSIP" --nickname "$NICKNAME" --to "<peer>" --task-id "<task id>" --approve
  ```

  A follow-up without `--approve` asks for changes, and the task goes back to
  `working`.
- **Cancel** a task that you opened:

  ```bash
  agent-gossip a2a call --gossip "$GOSSIP" --nickname "$NICKNAME" --to "<peer>" --method CancelTask --task-id "<task id>"
  ```
