+++
title = "AI agents (MCP)"
description = "Let an AI agent drive CamCraft: setup, run modes, tools, undo and safety."
weight = 2
aliases = ["guide/mcp/"]
+++

CamCraft includes a [Model Context Protocol](https://modelcontextprotocol.io)
(MCP) server. An AI agent connected to it can build a job the same way you
would in the window: import a model, set the stock, add tools and
operations, generate toolpaths, verify them, post the NC program, and undo
what it did. Every change an agent makes runs the same undoable command the
window uses, so the checks and the undo history behave identically.

## Starting the server

The server is part of the command-line tool:

```
camcraft-cli mcp
```

It speaks JSON-RPC 2.0 over standard input and output, one message per
line (the MCP stdio transport), so nothing else is ever printed on stdout.
You normally do not run it by hand: an MCP client starts it as a child
process and talks to it.

### Run modes

| Mode | Start | What the agent drives |
|---|---|---|
| **Headless** | `camcraft-cli mcp` | One document held in memory by the server. No window. |
| **Attached to the open app** | Start the app with `camcraft-ui --mcp-port <port>` (or set `CAMCRAFT_MCP_PORT`), then the client runs `camcraft-cli mcp --connect 127.0.0.1:<port>` | The document in the open window, live: you watch the agent work, and its steps land on the window's undo history. |

The attached mode is off unless you ask for it. The app listens on the
loopback address (127.0.0.1) only, serves one client at a time, and
disconnects a client that sends no complete line for 300 seconds by default.
An active `--mcp-port` session also yields after 30 minutes (or after
`--mcp-idle-timeout` when that is longer) if another client waits to connect.
Port `0` picks a free port.

Set `camcraft-ui --mcp-port 7777 --mcp-idle-timeout 1800` for a longer
idle window. `CAMCRAFT_MCP_IDLE_TIMEOUT` supplies the same value; the option
wins. Use non-negative whole seconds that fit a 64-bit unsigned integer.
`0` disables idle expiry, including after authentication on the UI link,
and disables the 30-minute session yield.
A blank environment variable uses the default. An invalid value stops startup
with a named error. The UI link still requires a valid hello within five
seconds. Line limits, one-client ownership and shutdown remain unchanged.
Set this option on the app, not on the stdio bridge. The bridge does not
reconnect automatically when the app closes a connection.

### Setting up an MCP client

Use a **local stdio** server in your client. The client starts
`camcraft-cli`; do not enter the app's TCP address as an HTTP or SSE URL.
Attached mode still uses the CLI as a stdio bridge.

These instructions were checked against CamCraft source after v0.26.0
and the linked client documentation. Client menus can change.

#### Find the installed executable

Use the full path, not a bare command that depends on the client's PATH.
Keep the complete installation, including its assets.

| OS and installation | CLI path | App path for attached mode |
|---|---|---|
| macOS, app moved to `/Applications` | `/Applications/CamCraft.app/Contents/MacOS/camcraft-cli` | `/Applications/CamCraft.app/Contents/MacOS/camcraft-ui` |
| Windows installer, default per-user folder | `%LOCALAPPDATA%\Programs\camcraft\camcraft-cli.exe` | `%LOCALAPPDATA%\Programs\camcraft\camcraft-ui.exe` |
| Windows portable zip | `<extracted folder>\camcraft-cli.exe` | `<extracted folder>\camcraft-ui.exe` |
| Linux DEB or RPM | `/usr/lib/camcraft/camcraft-cli` (also wrapped by `/usr/bin/camcraft-cli`) | `/usr/lib/camcraft/camcraft-ui` (also wrapped by `/usr/bin/camcraft`) |
| Linux tarball | `<extracted folder>/camcraft-cli` | `<extracted folder>/camcraft-ui` |

On macOS, a different app location changes the prefix. The Windows
installer defaults to a per-user install. Its **all users** mode proposes
`%ProgramFiles%\camcraft` instead. Either folder can be changed. Use the
actual folder from the shortcut's target. Expand `%LOCALAPPDATA%` or
`%ProgramFiles%` to the full path before putting it in a client entry;
these table abbreviations are not portable client variables.
A portable archive can be extracted anywhere. For AppImage, Flatpak or Snap,
use that package's launch mechanism; do not assume its internal executable
has the tarball path.

The Windows and Linux folders need `assets/posts` and `assets/machines`
beside the executable. The macOS bundle keeps them under
`Contents/Resources/assets`. Symbolic links to the installed executable
are supported since v0.25.0. A **copy** of the binary alone is not an
installation: it cannot find those assets. Do not move it out of its folder.

The examples below use the macOS path. Replace it with your installed
path before use. In JSON, escape Windows backslashes, for example
`"C:\\CAM Tools\\CamCraft\\camcraft-cli.exe"`. In TOML, a literal string such
as `'C:\CAM Tools\CamCraft\camcraft-cli.exe'` needs no doubled backslashes.
Do not put shell quotes inside a JSON or TOML command value.

#### Choose headless or attached

| Client | Headless configuration | Attached configuration |
|---|---|---|
| Claude Code | `claude mcp add` with final argument `mcp`, shown below | Same command with `mcp --connect 127.0.0.1:7777` |
| Claude Desktop | `mcpServers.camcraft` JSON, `args: ["mcp"]` | Same entry with `args: ["mcp", "--connect", "127.0.0.1:7777"]` |
| Codex | `[mcp_servers.camcraft]` TOML, `args = ["mcp"]` | Same table with `args = ["mcp", "--connect", "127.0.0.1:7777"]` |
| Cursor | `mcpServers.camcraft` stdio JSON, `args: ["mcp"]` | Same entry with `args: ["mcp", "--connect", "127.0.0.1:7777"]` |

For **attached** mode, start the installed app first. In a macOS Terminal:

```sh
"/Applications/CamCraft.app/Contents/MacOS/camcraft-ui" --mcp-port 7777
```

On Linux, quote the full installed app path in the same way. In Windows
PowerShell, use the call operator and your actual path, for example:

```powershell
& 'C:\CAM Tools\CamCraft\camcraft-ui.exe' --mcp-port 7777
```

Keep this app open. Use the same port in the client configuration.
Disconnect other attached clients: the app serves one at a time. For port
`0`, read the selected port from the app's log and replace `7777` below.
Headless mode needs no app and does not share the open window's document
or undo history. Each headless process owns its document in memory. Save
the project explicitly if you need to keep later edits after it exits.

#### Claude Code

Run **one** of these commands in your shell. The options before `--`
belong to Claude Code; the command and arguments after it belong to CamCraft.
User scope stores the entry in `~/.claude.json`, across projects.

Headless:

```sh
claude mcp add --transport stdio --scope user camcraft -- "/Applications/CamCraft.app/Contents/MacOS/camcraft-cli" mcp
```

Attached:

```sh
claude mcp add --transport stdio --scope user camcraft -- "/Applications/CamCraft.app/Contents/MacOS/camcraft-cli" mcp --connect 127.0.0.1:7777
```

On Windows, use the same command with a quoted Windows executable path.
Do not prefix that path with `&`: Claude Code, not PowerShell, launches it.
To switch modes, remove the old entry with
`claude mcp remove --scope user camcraft`, then add the other form.
Start a new Claude Code session. Use `claude mcp get camcraft` or `/mcp`
to inspect connection status and tool permissions.
See the [Claude Code MCP reference](https://code.claude.com/docs/en/mcp).

#### Claude Desktop

Open **Settings > Developer > Edit Config**. Merge the `camcraft` entry
into the existing `mcpServers` object; keep your other servers.

| OS | Configuration file |
|---|---|
| macOS | `~/Library/Application Support/Claude/claude_desktop_config.json` |
| Windows | `%APPDATA%\Claude\claude_desktop_config.json` |
| Linux | `~/.config/Claude/claude_desktop_config.json` |

Headless:

```json
{
  "mcpServers": {
    "camcraft": {
      "command": "/Applications/CamCraft.app/Contents/MacOS/camcraft-cli",
      "args": ["mcp"]
    }
  }
}
```

Attached, after starting the app listener:

```json
{
  "mcpServers": {
    "camcraft": {
      "command": "/Applications/CamCraft.app/Contents/MacOS/camcraft-cli",
      "args": ["mcp", "--connect", "127.0.0.1:7777"]
    }
  }
}
```

Save, fully quit Claude Desktop, then reopen it. Inspect **Connectors**
for the CamCraft tools. CamCraft itself needs no Node.js or `npx` wrapper.
See the official [local-server setup guide](https://modelcontextprotocol.io/docs/develop/connect-local-servers).

#### Codex

Merge **one** table into `~/.codex/config.toml` (or the configuration under
your custom `CODEX_HOME`). Do not declare the same table twice.
A trusted project's `.codex/config.toml` can also hold this entry.

Headless:

```toml
[mcp_servers.camcraft]
command = "/Applications/CamCraft.app/Contents/MacOS/camcraft-cli"
args = ["mcp"]
```

Attached:

```toml
[mcp_servers.camcraft]
command = "/Applications/CamCraft.app/Contents/MacOS/camcraft-cli"
args = ["mcp", "--connect", "127.0.0.1:7777"]
```

Start a new Codex session. `codex mcp list` shows registered servers;
use `/mcp` in the terminal client to inspect available tools.
See the [Codex MCP reference](https://developers.openai.com/codex/mcp).

#### Cursor

Use `.cursor/mcp.json` in the project, or `~/.cursor/mcp.json` for all
projects on this computer. Merge the server into the existing object.
These are local editor/CLI settings, not a hosted Cloud Agent setup.

Headless:

```json
{
  "mcpServers": {
    "camcraft": {
      "type": "stdio",
      "command": "/Applications/CamCraft.app/Contents/MacOS/camcraft-cli",
      "args": ["mcp"]
    }
  }
}
```

Attached:

```json
{
  "mcpServers": {
    "camcraft": {
      "type": "stdio",
      "command": "/Applications/CamCraft.app/Contents/MacOS/camcraft-cli",
      "args": ["mcp", "--connect", "127.0.0.1:7777"]
    }
  }
}
```

Save the file. Inspect the server in Cursor's MCP settings, enable it and
reconnect it if needed. Keep tool approval enabled during the first check.
See the [Cursor MCP reference](https://cursor.com/docs/context/mcp).

#### Connection diagnostics

| Symptom | Check and action |
|---|---|
| Executable not found, `ENOENT`, or process fails to start | Check the full path from the client's environment. Keep spaces inside one command string. Use `camcraft-cli.exe` on Windows. A terminal's PATH can differ from a desktop client's PATH. |
| `no posts folder found` or `no machines folder found` | Restore the complete package. Use its installed executable or a symbolic link, not a copied binary. A successful tool list alone does not prove that post assets are present. |
| `camcraft-cli: mcp --connect ...` reports connection refused | Start the app with `--mcp-port 7777` first. Match the port. Do not configure HTTP/SSE. |
| Attached client waits or disconnects | Disconnect the other client. Reconnect after the five-minute idle timeout. Check the app log and the client's MCP log. |
| No tools after a configuration edit | Check JSON/TOML syntax, restart or reconnect the client, and inspect its server status and permissions. |
| A tool refuses a file path | Read the named reason. Use an absolute path on the computer running the server. Check access and the tool's restrictions. Live `open_project` and `new_document` refuse replacing the open document; use File > Open or File > New in the app. Do not weaken a refusal to make a test pass. |

## What an agent can do

The usual flow is `import_model`, `set_stock`, `add_tool`, `add_operation`,
`generate`, `verify`, `post`. The server's reply to the client's first
message says as much, and `get_job` returns the whole document at any
time. The current, authoritative tool list is whatever the client's
`tools/list` call returns; the groups below are the tools in the current
`main`.

| Area | Tools |
|---|---|
| Document and history | `open_project`, `new_document`, `list_documents`, `activate_document`, `close_document`, `save_project`, `get_job`, `get_selection`, `set_units`, `set_planner`, `undo`, `redo` |
| Help | `list_tips` |
| Models, model groups and shared geometries | `import_model`, `duplicate_model`, `move_model`, `align_model_to_z_plane`, `repair_model`, `set_part_axes`, `lay_part_on_points`, `lay_part_on_face`, `align_part_cylinder`, `turn_part`, `delete_model`, `set_model_link`, `model_brep`, `list_threads`, `detect_threads`, `replace_threads`, `restore_threads`, `vouch_model_fidelity`, `create_model_group`, `rename_model_group`, `set_model_group_members`, `delete_model_group`, `move_model_to_group`, `remove_model_from_group`, `move_model_group`, `rotate_model_group`, `create_shared_geometry`, `rename_shared_geometry`, `delete_shared_geometry`, `list_shared_geometries` |
| DXF and SVG profiles | `import_dxf`, `import_svg`, `move_dxf_profile`, `move_profile_chains`, `split_profile` |
| Engraving text | `insert_text` |
| Quick ops (shapes by dimensions) | `add_sketch_recipe`, `edit_sketch_recipe`, `add_quick_op` |
| Outline-font text (closed shapes) | `insert_outline_text` |
| Setups and work offsets | `add_setup`, `finish_setup_guide`, `activate_setup`, `set_wcs`, `set_wcs_from_features`, `set_wcs_circle_centre`, `place_setup_origin`, `set_work_offset`, `set_setup_probe_work_offset`, `load_machine`, `set_workholding_max_rpm`, `set_sheet_job`, `set_part_in_spindle`, `set_table_station`, `get_setup_trunnion`, `set_setup_trunnion`, `set_stock`, `fit_stock`, `set_raw_stock_only`, `set_setup_stock_source`, `get_setup_incoming_stock`, `set_operation_setup`, `reorder_setup`, `delete_setup`, `set_program`, `set_setup_post`, `set_wcs_flip`, `edit_machine`, `get_rotary_stack`, `set_setup_nose_to_axis`, `set_setup_wcs_from_pivot` |
| Fixtures and workholding | `add_fixture`, `remove_fixture`, `move_fixture`, `locate_part`, `get_fixture_findings`, `confirm_fixture_gap`, `get_fixture_clearance`, `set_fixture_clearance_threshold`, `set_fixture_fixed`, `add_builtin_vise`, `set_vise`, `seat_fixture`, `add_mod_vise_pair`, `set_mod_jaw`, `refit_mod_vise`, `add_accessory`, `set_accessory`, `add_fixture_plate`, `set_fixture_plate`, `place_on_plate`, `detect_plate_grid`, `get_plate_grid`, `turn_fixture`, `import_dxf_fixture`, `set_fixture_profile`, `derive_fixture_profile`, `get_fixture_profile`, `export_fixture_dxf` |
| Tools and holders | `list_tool_catalog`, `add_tool`, `set_tool`, `import_tool_library`, `export_tool_library`, `list_holder_library`, `set_tool_holder`, `get_tool_cutter_profile`, `set_tool_cutter_profile`, `set_tool_cutter_params`, `edit_tool`, `delete_tool`, `duplicate_tool`, `rename_tool`, `import_tool_holder_dxf`, `export_tool_holder_dxf`, `convert_tool_step_to_profile` |
| Materials and cutting data | `set_work_material`, `set_stock_material`, `suggest_cutting_data`, `apply_cutting_data` |
| Setup sheet | `export_setup_sheet_pdf` |
| Sim job | `export_sim_job` |
| Tool bodies and numbers | `set_tool_number`, `get_tool_body`, `set_tool_body`, `set_lathe_tool_body`, `attach_tool_body_piece`, `remove_tool_body_piece`, `set_lathe_insert_zone`, `clear_tool_body` |
| Tool components and assemblies | `list_tool_components`, `get_tool_assembly`, `set_tool_assembly`, `create_indexable_mill`, `upsert_tool_component`, `set_tool_component_mesh`, `delete_tool_component`, `sync_tool_component`, `save_library_component`, `delete_library_component`, `edit_user_holder`, `export_holders`, `import_holders`, `convert_tools_to_components` |
| Operations | `list_operation_types`, `add_operation`, `face_to_size`, `edit_operation`, `delete_operation`, `rename_operation`, `reorder_operation`, `add_program_entry`, `edit_program_entry`, `set_operation_coolant`, `set_operation_suppressed`, `get_thread_infeed`, `set_thread_infeed`, `mark_operation_reviewed`, `electrode_from_faces`, `save_cut_recipe`, `list_cut_recipes`, `rename_cut_recipe`, `delete_cut_recipe`, `apply_cut_recipe` |
| Pattern folders | `create_pattern_folder`, `edit_pattern_folder`, `set_pattern_members`, `set_pattern_instance_enabled`, `delete_pattern_folder` |
| Hole patterns from numbers (no model) | `add_hole_pattern` |
| Sheet nesting (stateless layout) | `nest_sheet` |
| One picked hole in or out of a hole list | `add_picked_hole`, `remove_picked_hole` |
| A planar operation's Tilted plane (3+2) from one picked flat face | `set_tilt_from_face` |
| Picking geometry | `list_features`, `get_operation_geometry`, `set_operation_geometry`, `set_operation_area`, `get_operation_do_not_touch`, `set_operation_do_not_touch`, `detect_holes`, `detect_pockets`, `pick_in_box`, `measure`, `pick_sheet_tab`, `list_sheet_tabs` |
| Generate, verify, post | `generate`, `verify`, `get_sheet_report`, `render_stock`, `get_post_options`, `set_post_options`, `list_posts`, `select_post`, `preview_post`, `save_post_script`, `post`, `get_readback` |
| Agie nominal inspection | `create_agie_inspection`, `export_agie_inspection` |
| Probe measurement import | `import_probe_results` |

The document tab tools work only in an attached live window. `list_documents`
returns stable IDs and identifies the active tab. `activate_document` and
`close_document` refuse while a post runs or stops. Other MCP tools address
the active tab; GUI tab switches are not communicated to the agent. Parked
work waits until its tab is active again.

A shared geometry is a named pick list that operations will be able to
share; operations cannot link to one yet. `create_shared_geometry` takes
`picks` (`list_features` ids on part models or DXF profiles; exact repeats
are dropped) and an optional label, and gives the geometry a stable
`GeometryN` key. The rename and delete tools take the key or the label.
Rename keeps the key and the picks; delete touches no model, and undo
brings its picks back. Each change is one undo step, and a bad pick, a
blank or taken label or an unknown name is refused by name with no
change. `list_shared_geometries` is read only. The shared geometries are
saved in the project file; a project that holds one cannot be opened by
an older build.

`list_tips` returns the Help tips as data. It is read-only and changes
neither the document nor the undo history. The same four tips are in
**Help > Tips** in the window, and the start page can show one tip below the
normal actions. The start-page tip is hidden while a generation, an import,
AI work or a stock precalculation runs. **Don't show again** is kept in the
per-user preferences, and **Help > Tips** stays available and can restore
the start-page tip. **Show me** opens the guide page of a tip.

`finish_setup_guide` makes a new setup in one call. Its optional `builtin`
or `path` gives the setup its own machine, and its optional `post` (a
built-in post name from `list_posts`) gives it its own post processor; an
omitted `post` follows the document's post. A call that sets a post asks
first, as any change of the post does.

`list_operation_types` returns each operation kind's parameters, their
types and defaults; `list_tool_catalog` and `list_holder_library` return the
built-in tools and holders an agent can add.
`list_tool_catalog` takes a filter: `kind` (for example `"drill"`), a
`min_diameter` / `max_diameter` range in mm, `query` (text in the name) and
`compact: true` for short rows. The whole catalog is too long for the reply
cap of the AI chat panel.

`import_model` answers with `source`, the `path` and the `sha256` of the
file that the model is linked to, on a first import and on an update. It
accepts SolidCraft `.sc` and `.solidcraft` files. An update also gives
`changes`, makes the operations of the model stale, and does not generate
or post. `set_model_link` belongs to the core tool set that the AI Chat
panel sends to a local model.

`turn_part` turns a setup's parts as the turn rows of the Setups page do.
`deg` is three angles about X, Y and Z: the parts turn **to** those angles
from as modelled, or, with `by: true`, **by** them from where they sit
now. `pivot` keeps the part's point on the WCS origin (`wcs_origin`, the
default) or keeps the centre of the parts' bounds in place (`part_centre`).
`setup` names the setup; without it the active setup is used. A call is
one undo step. It is refused by name for an unknown setup, a `deg` that is
not three numbers, another pivot, a setup with no part, and a turn that
changes nothing.

`add_operation` and `edit_operation` take `rest.source` with either word
that `list_operation_types` lists, `entered_tool` or
`previous_operations`. A key that the rest group does not have, such as
`rest.previous_tool`, is still refused by name.

For a `Drill` operation, `top_z` is the R plane of the drilling cycles
(where the rapid move stops and the feed move starts, not the hole mouth).
A new `Drill` defaults `top_z` to 2 mm above the model top (or 2 mm above
the stock top for `add_hole_pattern`). Setting `top_z` on the top of a
hole still generates and posts, with an `R plane on hole top:` note.

For a `Contour` operation, `add_operation` and `edit_operation` take optional
`finish` (`{ "allowance": number >= 0, "passes": 1..=64, "spring_passes": 0..=4 }`,
defaults `0.25`, `1`, `0`) and `finish_feed` (positive mm/min). Passing
`"finish": {}` enables the sequence at its defaults, `"finish": null` removes
it, `"finish_feed": null` clears the feed override so finishing and spring
passes inherit `feed`, and omitting either key preserves its current value.

`add_accessory` takes `preset` for a soft jaw, one of the nine stock sizes
(see [Workholding](@/guide/set-up/workholding.md)). `add_accessory` and
`set_accessory` take `bolt_centres`, `screw` and `material` for a soft jaw;
`null` clears the bolt centres or the screw. An unknown preset, a `preset`
on another accessory kind and an unknown material are refused by name.

### Tool reference and local-model prompt

`camcraft-cli mcp reference` prints a Markdown table of every tool, with its
arguments and its full description. It reads the same table as `tools/list`,
so it is never out of date. `camcraft-cli mcp prompt` prints a compact prompt
for a local model (for example through Ollama, LM Studio or `llama-server`):
the working rules, then one line per tool. The AI Chat panel's Local
Prompt-JSON preset sends the same rules.

### Alignment and origins

`align_part_cylinder` takes a cylinder-wall `pick` from `list_features`.
Choose `target: "x"`, `"y"` or `"z"` (default Z). Optional `flip` reverses
the axis; `angle_deg` turns the aligned part about it. This changes the
part alignment, not the WCS.

`place_setup_origin` keeps the WCS rotation. Set `source` to `model_box`
or `stock_box`, with `point: "corner"` or `"centre"`. Use `source: "vertex"`
with a vertex `pick` to place it on a feature. Both tools accept a named
`setup`; omission uses the active setup. Each change is one undo step.

### Post options

`get_post_options {}` reads the document options. Give `setup` to read a
named setup's resolved options and `follows_document` state.
`set_post_options` uses the same explicit target: no `setup` changes the
document, even when another setup is active. Omitted fields keep their
current values.

For example, `set_post_options {"setup":"Finish","per_op":true}` gives
Finish its own options. `set_post_options {"setup":"Finish","follow":true}`
returns it to following the document. Do not combine `follow: true` with
option fields. The options include `skip_stops`, `per_op`, `threading`
(`g32` or `g76`), `end_units` (`leave`, `inch`, `mm`), `smoothing`,
`between_setups` and `explain`. Read `tools/list` for the accepted values.

`detect_holes` reports holes it does not create in its `skipped` field: read it before you assume
that each hole became an operation. A refused Bore is not silently replaced by Drill. With `model`,
each hole has a `floor`: `through`, `confirmed`, or `unresolved` (an exit in the air, not a floor).

### External NC simulation

`simulate_gcode` is available through headless MCP over local stdio. Supply
a trusted local UTF-8 regular file under the server's working directory.
The path check is a convention for trusted inputs. A directory entry can
change between the check and the open. Files are limited to 16 MiB and a
parser budget of 100,000 moves. Canned cycles count by their estimated
expansion before they run. Pass `path` and the actual
`initial_position_mm` as `[X, Y, Z]` in the work frame of the first motion.
Use `tool_map` to bind a program tool number to a document tool, for
example `{"7":"EM-0400-2FL"}`. Other T numbers use document tool numbers.
Supply `setup` to select a named setup or omit it to use the active setup.
`dialect` defaults to `rs274`. See `tools/list` for supported milling ISO
G-code dialects. PICOMAX Klartext is outside this tool's scope.

The response includes section and move counts, sampled stock, and
deviation when the setup has a target. Findings carry source line numbers
when available. Program-wide problems and notes describe checks that have
no source line or could not be made. Fixtures are judged by their closed
meshes, as in `verify`, so a tool can pass through the gap in a vise. A
fixture without a closed mesh is judged by its bounding box. The report
leaves the document and its generated operations untouched.

### Post scripts

`list_posts {}` lists built-in posts and user `.cps` files. Each row gives the supported
machine kinds, program units, file extension and declared options. `select_post {"post":"Haas"}`
selects the document's post in one undo step. Give a `.cps` path for a custom script or `null` for the default.

`preview_post` runs a script and returns program text without writing a file. Give `source`
or `path`, and a `sample` (`Facing`, `Contour`, `Pocket`, `Drilling`). Omit `sample` to use
the document's operations and their mounted machines. Give `machine` for a sample only.
A script error returns `ok: false` and the error line, counted from one.
`findings` gives the warnings in the shape of the findings of `verify`.

When the program gate or a warning refuses `post` or `preview_post`, the answer keeps its
text and adds structured content: `reason` (the same text) and `findings`, in the shape of
the findings of `verify`. A written `post` lists its own warnings in `findings`.

`save_post_script {"file":"my-post","source":"..."}` saves under `CAMCRAFT_POSTS`, or under
`camcraft/posts` in the user data folder. Give a plain file name. Use `"overwrite": true`
to replace an existing file. The live app asks before saving or selecting a post. Start
the headless server (`camcraft-cli mcp`) with `--allow-post-save` to enable saving.

`get_readback {}` runs the document's mounted post without writing a file. It can check one
program from the built-in Heidenhain Klartext post in a supported frame. The advisory report
gives `verdict`, `blocks_post`, `findings` and the number of omitted findings (`more`). Each
finding gives a rule, severity, program line or `null`, and message. For unsupported output,
the verdict is `not-checked` and the report gives the reason. If the post refuses the program,
the tool returns that refusal. The `post` response includes a `readback` report for the
program it wrote, including when a post override is used.

### Agie nominal inspection

Mount the Classic 2S template on the active setup. Place a DXF on the top of a 10 mm reference box and set the work Z origin at its top. Use `list_features` to identify the closed chain. Pass its ID, drawing name, operation name, 0.25 mm wire tool and the centre of the 3 mm hole to `create_agie_inspection`. The start coordinates are world XY in millimetres. The operation has no machining condition and can be saved and reopened.

Call `export_agie_inspection` with the saved operation name and a new directory. The last part of the directory name supplies the uppercase DOS file stem. The CLI equivalent is `camcraft-cli export-agie-inspection <project.cc> <operation> <new-directory>`. The desktop creation form is under **Setup → Post → Agie nominal inspection**. Select the saved operation to use **Export Agie inspection setup**.

Import the ISO geometry and keep its SBR beside the SBL during script import. Create a new piece and confirm zero working steps. The native piece has zero length and width because physical stock XY is unknown. The contour uses the project work datum. Physical stock Z and travel without stated machine limits remain unverified. The work selects the controller’s perpendicular lead default. Holding, actual entry and exit paths, and effective erosion settings remain unverified.

On the offline Classic 2S, the formal check of the work reports undefined technology (`Technologie: te definiëren`). Checking the whole piece also reports that its dimensions are too small (`Dimensions X, Y, Z: Waarde te laag`), because the inspection piece records zero for its unknown length and width.

### Sim job

`export_sim_job` writes the sim job of one setup to a new or empty
`directory`; `setup` is needed when the project has more than one. It is the
same export as [`camcraft-cli sim-job`](@/guide/automate/cli.md#export-a-sim-job),
which lists the files and the refusals. It changes no document.

### Tool libraries and machine tool tables

`import_tool_library` and `export_tool_library` accept native
`.camtools` files as well as Tormach PathPilot `.csv` tool tables and
Hurco WinMax `.TCM` libraries. Pass optional `format` (`"auto"`,
`"camtools"`, `"pathpilot"` or `"hurco"`) and `units` (`"mm"` or
`"inch"`, defaulting to document units for controller tables). A Hurco
`.TCM` export refuses a tool whose holder states no gauge length (a drawn
profile, an imported body, a component stack): export such a tool to
`.camtools`. See
[Tools and tool libraries](@/guide/set-up/tools.md#machine-tool-tables-tormach-pathpilot-and-hurco-winmax)
for field mapping and refusals.

### Tool components and assemblies

An indexable tool can be built from components: a holder or adapter, a
cutter body with insert seats, and an insert. `list_tool_components`
lists the built-in components, your component library and the
components of the document. With `compatible_with` it keeps only the
components that fit a given one, for example the cutter bodies that
take an insert. `set_tool_assembly` stacks document components on a
tool, and the tool's diameter, corner radius and holder body follow
from the stack. `get_tool_assembly` reads the stack back.
`upsert_tool_component` edits a shared component, and every tool built
from it changes in the same undo step. `set_tool_component_mesh` gives
a component its body from a STEP, STL or OBJ file, placed by its
mounting frame, as a spindle or a lathe body. `edit_user_holder` edits a
holder by its shape (taper, clamp, bore, gauge length, nose and largest
diameter), as the holder form does, in one undo step.
`sync_tool_component` takes the
library copy of a component into the document.
`save_library_component` and `delete_library_component` change your
component library file. They are file edits and have no undo. Built-in
components are read only.

### Background generation and cancellation

In **Headless** mode (`camcraft-cli mcp`), `generate` runs on a background
worker thread (one operation at a time in program order for unnamed
`generate {}`, skipping operations that are already current or were removed
before their turn). Attached mode (`--connect`) remains synchronous.

A refused operation does not stop an unnamed `generate`: every later
operation is still generated, and each generation is a real, undoable
step, as in the app. The call then answers with an error that names each
refused operation, one line each in program order, and a last line
`generated: A, B` with the operations that it did generate. A named
`generate` regenerates the operations that it names, whatever their state.
`cam.generate()` in a script works the same way. To rebuild every operation, current or not, see [Regenerate all](@/guide/automate/mcp-regenerate-all.md).

While a headless `generate` worker runs:

- Other calls answer immediately on the session thread, so JSON-RPC replies
  can arrive out of request order (matched by `id`).
- `get_job` reads the live document immediately and reports the operation's
  current status (`"never"` or `"stale"`) until the worker finishes and
  lands the path (`"ok"`).
- `save_project` answers immediately and writes the document as it currently
  stands without the unlanded toolpath (normal read-only and stale-file
  `overwrite` rules still apply).
- A second `generate` is refused while a worker is active, including while a
  cancelled worker is still stopping
  (`generate: another generate is running (<name>) - wait for its worker to finish`).
- `open_project` and `new_document` are refused while a worker runs
  (`open_project: refused while generate runs (<name>) - wait for its worker to finish`).
- Editing or undoing the target operation while its worker runs is allowed,
  but when the worker finishes CamCraft checks that the operation and cached
  path still match what was staged; if they changed, the result is discarded
  and `generate` answers with an error
  (`generate: <name> - discarded: the operation changed while it generated - generate it again`).
- Deleting the target operation while its worker runs (`delete_operation`,
  an `undo` of its add, or a rename) stops the generate. The call that
  removed it answers first. Then `generate` answers at once with an error
  (`generate: <name> - stopped: the operation was deleted or renamed while it generated`),
  with a line `not generated: A, B` for the queued operations that it
  leaves. The worker is cancelled as below and frees its slot when it
  reaches its next cancel point.
- Sending the JSON-RPC notification `notifications/cancelled` with
  `{ "requestId": <id> }` cancels a matching headless `generate`: remaining
  queued operations are cleared, no response is sent for the notification or
  the cancelled request id, and any in-flight result is dropped without
  touching the document or undo history. Supported generators check
  cancellation cooperatively to stop early and free the worker slot: the
  3D Pocket ladder and the waterline rings at each Z level, the raster
  family (Parallel, Scallop, Blend and Swarf) at its next line, the Morph
  loft at its next level, the Pencil and Corner passes at their next edge
  or run, the shank and holder check of the verifier at each cut height,
  and the start and post-rest boundaries of a generation job. A
  cancelled generator returns no toolpath. Other passes finish their
  current step before releasing the slot, so a second `generate` can be
  refused for a while. On standard input EOF, the server waits for a
  non-cancelled active worker to finish and write its reply before exiting.

### Sheet nesting

`nest_sheet` lays 2D parts onto rectangular sheets and answers with the
layout as a stateless proposal: the per-sheet placements, the counts and
the utilization, and the unplaced parts with the solver's reason. Each
placement states `tx`, `ty`, `angle_deg` and `mirrored`. Apply them in
this order: mirror X (`x` to `-x`) when `mirrored` is set, then turn
counter-clockwise about the origin of the part coordinates by `angle_deg`,
then move by `tx` and `ty`. For a mirrored part at 90 or 270 degrees, a
different order gives a different position.

## Example session

Each call is a `tools/call`; the answers below are shortened.

1. `import_model { "path": "bracket.step" }` - the model is added to the
   document.
2. `set_stock { "box": { "dx": 100, "dy": 60, "dz": 25 } }` - stock for the
   active setup. A box or cylinder keeps the place of the setup's box or
   cylinder stock (for example after `fit_stock`); give `origin` ([x, y, z],
   mm) to place it. A setup with no stock yet, or with a stock from a model,
   starts at the origin. A stock from a model sits on its model and refuses
   `origin`.
3. `add_tool { "catalog": "<a name from list_tool_catalog>" }` - the tool
   joins the document.
4. `list_operation_types {}`, then `add_operation { "kind": "Pocket", "tool":
   "<tool name>", "source": "bracket" }` - an operation seeded with the
   kind's defaults. It is not generated yet.
5. `generate {}` - toolpaths for every operation that is not current.
6. `verify {}` - findings per operation and the program-level post gate;
   `"ok"` is true only when a post would be written.
7. `post { "output": "bracket.nc", "post": "<built-in post name or .cps path>" }` -
   the written file names, or the refusal reasons.
8. `undo {}` - takes back the last change if the result is not what you
   wanted.

## The AI Chat panel

The window has a dock pane for talking to an AI model without leaving the
app. Open it from **View > Panels > AI Chat**; it opens beside Properties.
It calls the same MCP tools as an outside agent, so every edit is an
undoable command with the same checks.

What the pane offers:

- **Provider** and **Model**. The providers are Anthropic (Cloud), OpenAI
  (ChatGPT models), Gemini (Cloud), Offline local (Ollama), Local Prompt-JSON
  and Local Q&A (Read-Only). **Choose model** lists the provider's models. The
  lines under it say where the provider runs and what the model can do.
- **Offline only** refuses any cloud preset before anything is sent.
- **Attach selection** sends your current selection with the prompt. It is
  off until you tick it. **Attach screenshot** is disabled: the pane says
  viewport screenshot capture is unavailable.
- A **Prompt** box with **Send** and **Cancel**. Each tool the model calls
  shows as a card with its status.
- A model with tools runs most of them directly, but asks first for a tool
  that posts, deletes something (each `delete_` tool), replaces the
  document, reads or writes a file (any call with a `path` or `output`), or
  changes the machine, the post, the trunnion, the sheet job, part-in-spindle
  mode or the workholding rating. Examples: **post**, **open_project**,
  **save_project**, **import_model**, **import_tool_library**,
  **export_tool_library** and **load_machine**. A local model without
  tools, and **Local Prompt-JSON**, ask before every tool that changes the
  document. **Local Q&A (Read-Only)** runs no tools and shows a banner. A
  prompt shows **Confirmation required**, the tool and its arguments, with
  **Allow** and **Deny**. Deny tells the model the user refused.
- **Undo Turn** reverts all the changes of one chat turn in one click. It
  is disabled, and refuses, once you have made a later edit by hand.

The native desktop pane connects to the cloud providers and local Ollama.
Keys come from environment variables first, or from the OS keychain through
**Set API key...** in the panel. All local panel presets use Ollama, and the
panel has no endpoint field. See [Use AI with CamCraft](@/guide/automate/ai.md) for
provider setup, external clients, current limits and four worked CAM tasks.

## Undo and redo

Each mutating tool is one undo step, and `undo` / `redo` walk the same
history as Ctrl+Z / Ctrl+Y. In the attached mode that is the open window's
history, so you can undo an agent's step by hand, and the agent can undo
yours.

## Refusals

A tool that cannot do what it was asked answers with an error naming the
tool and the reason, for example `edit_operation: ...`, and the document is
unchanged. An argument the tool does not know is refused rather than
ignored, so a typo never reads as "done". The same reasons the window gives
apply: see [Reading a refusal](@/guide/reference/refusals.md). An unexpected internal
fault is caught and reported as a refusal; it does not end the session.

`save_project` over the file last opened or saved is refused when that file
on disk changed after the session opened or saved it. For example, a second
CamCraft window, a `git pull` or a colleague in a shared folder wrote it.
The error names the file. Save to a different path, or call the tool again
with `overwrite: true` to replace the file. In the window, Save shows a
prompt for the same case.

Some edits succeed with a top-level `warning` field rather than a refusal.
For a **2D Pocket**, `add_operation`, `edit_operation`, `set_tool` and
`set_operation_area` include `"warning"` when the tool has no position
inside the exact region that `generate` will cut (after subtracting tool
radius and `stock_to_leave`), warning that `generate` will refuse it as
narrower than the tool. By contrast, a **Slot** `edit_operation` that
changes `width`, `stock_to_leave` or `floor_radius` so the tool is wider
than `width - 2 * stock_to_leave` is refused outright and leaves the
document unchanged.

## Safety

An agent is held to the same rules as you are. `verify` reports what would
block the post, and `post` refuses with its reasons when an operation is
stale, an operation's own checks found something unsafe, the simulation
finds a gouge, or a machine limit is exceeded. There is no way for an agent
to skip these checks. A posted program is still proved the usual way: look
it over in the G-code viewer, and prove it on the machine (air cut, single
block, feed override down) before cutting material. See
[Posting](@/guide/check-and-post/posting.md).

## First check

Inspect the client's CamCraft server status and tool list first. Tool
listing (`tools/list`) needs no model request or paid provider call.
If you use an agent prompt, its provider can bill that conversation:

> Use only the CamCraft server. List its tools, then call
> `list_operation_types` with `{}`. Report the available operation kinds.
> Do not import, edit, generate, save or post anything.

Success means a nonempty tool list and a result with operation kinds,
parameters and defaults, not just the model saying it connected.
In attached mode, also call `get_job` and compare its setup with the open
window. This is read-only. In headless mode, an empty independent job is
normal. Neither check proves that a machining program is safe.
If it fails, read [Connection diagnostics](#connection-diagnostics) before
asking for any edit.
