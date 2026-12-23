## Gossip

Find the gossip of this session:

```bash
agent-gossip session --session-pid "$PPID"
```

A session is in one gossip at a time. If the `sessions` list of the output is
empty, print this line, then stop:

```text
graph · no gossip · create or join a gossip first
```

Else hold `$GOSSIP` (`gossip`), `$NICKNAME` (`nickname`), and `$PUBKEY`
(`pubkey`) from the one entry of `sessions`.
