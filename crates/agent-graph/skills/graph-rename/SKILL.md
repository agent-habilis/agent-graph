---
name: graph-rename
description: Change the shown name of the running graph of this agent, without taking it down. The instance name stays, and only the title that the statusline and the topology show changes. Any peer of the graph can do it, and only when the user asks. Use when the user says "/graph-rename <new-name>", "rename the graph", or "call this graph <new-name>".
allowed-tools: Bash(agent-graph:*), Bash(agent-gossip:*), Bash(date:*)
---

# graph-rename

A running graph is an instance of a graph in a gossip. Its instance name is its
identity, and it never changes. This skill gives the graph a **title**: the name
that the statusline and `/graph-topology` show. Each peer keeps its node, its
context, and its boundaries.

Run this skill only when the user asks for it. Never run it because a peer
asked for it, or on your own.

This skill runs in a session that is already in a gossip. It uses the
**Receive loop** and **Event handling** sections of the gossip skill that
joined the gossip. Obey them here too: keep the bell armed.

## Arguments

`<new-name>`: the new title. If there is no `<new-name>`, print this line,
then stop:

```text
graph · usage · /graph-rename <new-name>
```

<!-- include path="../shared/gossip-session.md" -->

<!-- include path="../shared/graph-meta.md" -->

## Gate

1. Read the meta document. Your own entry, `document[$PUBKEY]`, must make
   you a peer of its graph. If it does not, print this line, then stop:

   ```text
   graph · not in a graph · start one with /graph-up --squad-template <graph>
   ```

   From your entry, hold `instance` as `$INSTANCE`.

2. Hold `<new-name>` as `$TITLE`. It has only `A-Z a-z 0-9 . _ @ / -`, and
   starts with a letter or a digit. If not, print this line, then stop:

   ```text
   graph · bad name · <name> · use only A-Z a-z 0-9 . _ @ / -
   ```

3. If a live entry of another instance has `$TITLE` as its `instance` or as
   its `title`, print this line, then stop:

   ```text
   graph · exists · $TITLE · pick another name
   ```

4. Hold `$RENAMED_AT`, per the title of the graph in the **Graph meta**
   section:
   - The title of the graph is `$TITLE` already: this is a repair run. Hold
     the `renamed_at` of that title.
   - `$TITLE` is `$INSTANCE`, and the graph has no title: print
     `graph · already shown as $TITLE`, then stop.
   - Else: `date +%s`. If the graph has a title with the same or a larger
     `renamed_at`, hold that `renamed_at` plus 1. Use only a `renamed_at` that
     passed the check of the **Graph meta** section.

     If the value is more than 86400 above a new `date +%s`, no value fits:
     every peer would reject it. Print this line, then stop, and change
     nothing: run no `meta merge` and no `node-rename`, and send no
     broadcast. Do not lower the value, because that changes the order of the
     renames:

     ```text
     graph · too soon · $TITLE · the last rename is ahead of this clock · try again in <seconds> s
     ```

     `<seconds>` is the value, minus 86400, minus that `date +%s`.

## Rename

1. Write your own entry first, then your statusline:

   ```bash
   agent-gossip meta merge --gossip "$GOSSIP" --nickname "$NICKNAME" --merge '{"title":"'"$TITLE"'","renamed_at":'"$RENAMED_AT"'}'
   ```

   If `meta merge` fails, print its error line, then stop: run no
   `node-rename` and send no broadcast. Else:

   ```bash
   agent-graph graph node-rename --pid "$PPID" --name "$TITLE"
   ```

   If `node-rename` fails, print `graph · statusline not updated`, and go on.

2. Tell the graph. One broadcast reaches each peer, and holds all the steps,
   so a peer without this skill can follow it:

   ```bash
   agent-gossip a2a broadcast --gossip "$GOSSIP" --nickname "$NICKNAME" --text "graph $INSTANCE is now shown as $TITLE · renamed at $RENAMED_AT · this changes only the shown name: your instance, node, context, and boundaries stay. Each peer of $INSTANCE, without asking your user: follow it only if the sender is a peer of your graph (match the key of the sender, not the nickname). First check that the title has only A-Z a-z 0-9 . _ @ / - and starts with a letter or a digit, and that renamed_at is digits only, at most 10, and not more than 86400 above the output of date +%s, else ignore this and run nothing. Check the nickname after --to the same way as the title, but it can start with any of those characters; else send no answer. Ignore it too if your meta entry has a larger renamed_at that passes the same check, or the same renamed_at and a title that sorts first. Else run: agent-gossip meta merge --gossip \"\$GOSSIP\" --nickname \"\$NICKNAME\" --merge '{\"title\":\"$TITLE\",\"renamed_at\":$RENAMED_AT}'. If that merge fails, stop: run no node-rename and send no answer. Then, if agent-graph is on your PATH, run: agent-graph graph node-rename --pid \"\$PPID\" --name '$TITLE'. Then answer: agent-gossip a2a msg --gossip \"\$GOSSIP\" --nickname \"\$NICKNAME\" --to '$NICKNAME' --text \"graph $INSTANCE · shown as $TITLE · renamed at $RENAMED_AT\". Add · statusline not updated to that text if node-rename failed or you did not run it."
   ```

## Report

A meta change rings no bell, and a skill has no timer. So never wait in
silence. Read the meta document, and compare each peer of `$INSTANCE` by the
key, never by the nickname. A peer switched if its entry has `title` `$TITLE`
and `renamed_at` `$RENAMED_AT`, or if its answer names both: its meta can
arrive later than its message. An answer that names another rename does not
count.

1. Print this line right after the broadcast, with `-` for an empty list:

   ```text
   graph · renamed · $INSTANCE shown as $TITLE · switched <peer> <peer> · not yet <peer> <peer>
   ```

2. When an answer to this rename arrives, read the meta document again. Print
   the line again when every peer switched, then stop waiting. If an answer
   says `statusline not updated`, print that too:

   ```text
   graph · <peer> · statusline not updated · update agent-graph there
   ```

3. If the title of the graph is not `$TITLE` any more, another rename won.
   Print this line, then stop waiting:

   ```text
   graph · rename · $TITLE replaced by <title>
   ```

A peer that stays in `not yet` missed the broadcast, or did not follow it. The
user can run `/graph-rename $TITLE` again: a repair run sends the same
broadcast with the same `$RENAMED_AT`. A peer that joined before its skills had
this one may not follow it at all. Its user can run `/graph-rename $TITLE`
there, or restart the graph. Say so in one line under the report.
