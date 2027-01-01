---
title: Write a graph
description: The folders, the frontmatter, the diagram, the edges, the number of agents, and how to check a graph.
---

# Write a graph

A graph is a folder of Markdown files. The fastest way to start is to copy one
of the starter teams and to change it. This page builds a small one: a writer
who leads, and a reviewer.

## The folders

```text
.agent-graph/graphs/article/
  index.md
  nodes/
    writer/index.md
    reviewer/index.md
```

The first `index.md` is the graph. Each of the others is a node of it. A
standalone node has its own folder, such as `.agent-graph/nodes/worker/`.

agent-graph looks for `.agent-graph/` in the current folder and in each folder
above it. If two of them have a graph with the same name, the nearest one wins.

## The graph

This is `graphs/article/index.md`:

````markdown
---
type: Graph
description: One writer and one reviewer.
scope: project
---

```mermaid
flowchart LR
  subgraph article
    writer(("writer")):::lead
    reviewer(("reviewer"))
    writer ask-review@-->|"ask for review"| reviewer
    reviewer findings@-->|"findings"| writer
  end
```

## Boundaries

- No file changes outside the working tree.

## Edges

### ask-review

The writer sends the path of the draft to the reviewer.

### findings

The reviewer sends its findings, one per line, the most severe first.
````

- The diagram is a Mermaid flowchart. Each subgraph is a team, and the name of a
  node in it is the name of its folder.
- `:::lead` marks the lead. A team has exactly one.
- The name of an edge stands before `@-->`. Each edge has a name, and a section
  with that name under `## Edges`.
- `## Boundaries` is optional. It holds only a list with `-`.

| Key | | What it is |
|---|---|---|
| `type` | required | `Graph` |
| `description` | required | One line for the list of graphs |
| `scope` | required | `branch` or `project`: what one team works on |
| `title` | optional | The name of the graph on the statusline |
| `icon` | optional | One Nerd Font glyph for the statusline |

## The nodes

This is `graphs/article/nodes/writer/index.md`:

```markdown
---
type: Node
description: Write the draft, and change it after the review.
---

# Writer

You write the draft, and you talk to the user.

1. Write the draft.
2. Ask the reviewer for a review.
3. Change the draft, and give it to the user.
```

And this is `graphs/article/nodes/reviewer/index.md`:

```markdown
---
type: Node
description: Read the draft and find what is wrong or not clear.
count: 2
model: opus
---

# Reviewer

You read the draft that the writer sends, and report what you find.

## Boundaries

- No file changes.
```

| Key | | What it is |
|---|---|---|
| `type` | required | `Node` |
| `description` | required | One line |
| `title` | optional | A name for people |
| `tags` | optional | A list on one line, such as `[review, docs]` |
| `icon` | optional | One Nerd Font glyph for the statusline |
| `count` | optional | How many agents the node takes. Without it, 1 |
| `model` | optional | The model that the node prefers |

> [!WARNING]
> Boundaries are instructions, and the model is a preference: agent-graph
> enforces neither. See [Concepts](/docs/concepts#boundaries).

## Any number of agents

With `count: "*"`, a node takes any number of agents, also none. The start of the
graph does not offer it to anyone. You ask for each agent with an
[invite](/docs/run-a-team#invite-one-more-agent).

- Write the star with quotes. Without them, the node is not valid.
- The lead has a `count` of 1.
- Each agent needs agent-graph 0.4.0 or later.

## Share text between nodes

A line that holds only `@` and a path is replaced with the text of that file,
without its frontmatter:

```markdown
@../../shared/style.md
```

The path starts at the folder of the file that holds the line. The file must be
inside the folder of the graph. An `@` line in a code block stays as it is.
Under `## Boundaries`, only list items are valid, so put an `@` line above it.

## Check it

```sh
agent-graph graph lint article
```

It prints one line for each error, with the file and the line, and nothing if
the graph is right. It finds, for example, a missing node, an edge with no name
or a team with no lead. Without a name, it checks every graph.

To read what an agent gets as the reviewer, the graph and then the node:

```sh
agent-graph graph node-up article/reviewer
```

Your agent can do the check too. Ask it to check the graph.
