---
default: minor
---

# `agent-graph topology` shows a topology full screen

The tree always fits the width of the terminal: siblings that do not fit side by side continue on more lines, and a small window gets less free space. It scrolls up and down with the mouse (drag or wheel) and the keys. Each node shows its name and its role, with an icon that needs a Nerd Font. A box with a title goes around the nodes that are on the same machine. Each level has its own color, and an arrow and an animation show the direction of each edge. For now it draws an example tree with random names and roles, and made-up machines, not a graph. `agent-graph graph topology` still draws a running graph.

To build from source you now need `nightly-2026-08-21`: see the install section of the README. The Homebrew install does not change.
