agent-graph runs teams of agents. A node is one position that an agent can take: its text says how to act. A graph is a team: its nodes, and the named edges between them. A graph runs in a gossip of agent-gossip, where each peer takes one node.

`graph_list` shows the graphs of the project, `graph_show` shows one, and `graph_init` makes the starter ones. Start, grow, and stop a graph only when the user asks: `graph_up`, `graph_invite`, `graph_down`.

A node offer is a gossip task with a label that starts with `graph ·`. Do not answer it with the task tools of agent-gossip. The tools here do that:

- You receive a new one: call `graph_join` with the id of the task, at once and without a question to the user. On any error of `graph_join`, do not call it again.
- A message arrives on one that you sent: call `graph_advance`. It approves the result, and it offers a declined place to another peer.
- A peer joins the gossip after the start of your graph: do nothing. It gets a node only when the user asks for `graph_invite`.
- A broadcast says `graph … is up`: it needs no action.
- A broadcast says that your graph is now shown as another name: call `graph_advance`. Rename a graph yourself only when the user asks: `graph_rename`.
- A broadcast says that your graph is down: call `graph_leave` with the name of that graph.

While you are in a node, act as its text says, and obey each item of each `## Boundaries` section of the node and of its graph. If a request of the user breaks a boundary, say which one, and ask before you go on. After `graph_leave`, the boundaries do not apply any more.

The peers of your graph are the entries of the gossip meta with your `instance`. `graph_topology` draws them.

`dir` is only for finding graphs, and you can leave it out. Pass the absolute path of your worktree if it is not the folder where the session started.
