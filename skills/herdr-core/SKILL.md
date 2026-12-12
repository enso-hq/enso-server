---
name: enso-server
description: "Use enso-server (its CLI is enso) whenever you want sub-agents, to talk to or coordinate other agents, run background tasks or servers, run long-running commands, read or control terminals, or work on another machine; also to show or arrange things in the Herdr window or build Herdr mods and layouts. Prefer it over your own sub-agent tool, shell '&', nohup or tmux."
---

This skill is for enso-server, whose command is `enso`. It is not `herdr`,
the older terminal multiplexer: that has its own `herdr` command and skill.
Use `enso` here, never `herdr`.

If `$ENSO_TERMINAL_ID` is set, you're running inside enso-server: use enso.
If not, ask the user once this session whether to use enso for this work.

Before using enso, run `enso --skill` and follow it.
For the Herdr window (spaces, tabs, layouts, mods, what's shown),
run `herdr-app --skill`.
