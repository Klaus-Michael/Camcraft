+++
title = "Regenerate all from an agent"
description = "Rebuild every toolpath of the program through MCP, as one undo step."
weight = 4
+++

An agent connected to the [MCP server](@/guide/automate/mcp.md) can rebuild
the whole program, like **Regenerate all** in the app:

```
generate { "all": true }
```

- Every operation of the program is regenerated in program order, current or
  not.
- The whole call is one undo step: one `undo` gives back every earlier result.
- A refused operation does not stop the call. The error names each refused
  operation, one line each, then `generated: A, B` with the operations that
  were generated.
- `all` cannot be given with `name`. `all: false` is the same as a plain
  `generate`, which skips the operations that are already current.

In **Headless** mode (`camcraft-cli mcp`) the call runs on the background
worker, one operation at a time, and writes nothing until the last one is
done:

- A `notifications/cancelled` for the call leaves the document as it was.
- An edit or an undo while it runs discards the whole call
  (`generate: regenerate all discarded: the document changed while it ran -
  nothing was written; run it again`).
- A second `generate` is refused while it runs.

In the attached mode (`--connect`) the call runs synchronously.
