## #8180 - The planner choice through MCP, a script and the CLI

**Decided.**

1. **One MCP tool, `set_planner`** (`mcp/planner_tools.rs`), `"v1"` or
   `"v2"`. It puts the choice on the session's world, as the app's Settings
   control DEBUGGING V2 PATHS does: not in the project file, not an undo
   step; a new session is v1. The answer gives the choice, the planner in
   force and the `CAMCRAFT_PLANNER` override text when the variable is set
   (it wins, as in the app).
2. **Refused in the live window** (`LIVE_REFUSED`, by name): the window's
   Settings control owns the choice and puts it on the world each frame, so
   a live `set_planner` would be undone at the next frame without a word.
3. **The script function is `cam.call("set_planner", ...)`**, the route each
   MCP tool has in a script. A new `cam` verb would grow `script/mod.rs`,
   which is at the 400-line limit, and the verb table, for the same call.
4. **The CLI option is `process --planner <v1|v2>`.** The `process` lane is
   a script run; the option adds the `cam.call` line after the load and
   before the generate. A word other than v1 or v2 is a usage error (exit 2).
5. **`planner` and `experimental` on each operation row** of `get_job`, of
   the generate answer and of `cam.operations()` (`posting::planner_fields`):
   the planner of the current path (v2 when it carries the V2 note), and
   whether the post refuses it. No key when the operation has no path.
6. **The post refusal keeps its text.** It names the operation and the
   setting (DEBUGGING V2 PATHS), which is the name the tool, the option and
   the app share.

**For the maintainer (process files, not in this PR).** The `camcraft-mcp`
skill has no row for `set_planner`; a skill row is a process file change
(**Process files**). The MCP reference (`docs/agents/mcp-tools.md`, made by
`camcraft-cli mcp reference`) and the site guide name the tool; the CLI
skill text (`crates/app/src/cli_skill.md`, not a process file) has an
example, and its command reference is the help text.

**Pins** (`crates/app/tests/mcp_planner.rs`): MCP v2 Contour with the two
fields and the post refusal, and a phase-1 kind that V2 does not plan
refused by name; a new session v1 and no planner in the project; the script
route; the CLI option (v1 posts, v2 refuses, a bad word exits 2); the live
refusal. The field pins are red without `planner_fields`.
