---
default: minor
---

# Rename a running graph with /graph-rename

`/graph-rename <new-name>` changes the shown name of a running graph without
taking it down. The instance name stays the identity, and the meta entry of
each peer gets `title` and `renamed_at`. The new `graph node-rename` command
sets the name in the statusline file, and `graph topology` shows the title and
accepts it as `--name`.
