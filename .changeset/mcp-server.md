---
default: major
---

# An MCP server in place of the skills

`agent-graph mcp` serves the graphs to an agent as typed tools, and `plug` registers it with Claude Code, Codex, agy, Claude Desktop, pi, Cursor, and opencode. The `/graph-*` skills are gone. After an upgrade, the first `agent-graph` command registers the server with each agent that has the old skills, and removes them.

- The server runs `agent-gossip` for the session, so an agent starts a graph with one call. A peer takes a node with one call too: `graph_join` with the id of the offer.
- The files of a graph go to a peer through the shared state of the gossip, checked by their hash. No extra task and no file transfer is necessary.
- A peer without agent-graph has one way to join, with the agent-gossip tools.
- Each peer of a graph writes `role` in its meta entry, the text that `agent-gossip` shows in its header: `<node> in graph <title or instance>`.
- `up`, `invite`, `topology`, and `down` are MCP prompts. A harness that shows prompts has them as commands.
- `plug --path` and `unplug --path` are gone.
- A node offer of an older version is not compatible: upgrade each peer of the gossip.
