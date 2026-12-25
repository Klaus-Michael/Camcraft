+++
title = "Command line"
description = "Process projects and scripts without a window, or send MCP calls to a running window."
weight = 1
aliases = ["guide/cli/"]
+++

`camcraft-cli` normally runs headless: the same commands and the same post
gate as the window, with no UI. With `--ui`, it controls an existing window
instead. Build it as shown in [Install](@/guide/getting-started/install.md)
(a debug build is `target/debug/camcraft-cli`; a release build is
`target/release/camcraft-cli`). The headless output examples below were run against the
0.18.0 build from this repository, from the repository root, and the output
is trimmed where noted. Log lines (timestamps) are shortened to their
message.

## Open a file in the window

Use the desktop executable `camcraft-ui` to open one file from the
command line. This starts a new window; it is separate from the `--ui`
connection to an existing window described below.

```sh
camcraft-ui part.step
camcraft-ui job.cc
camcraft-ui --mcp-port 7915 part.stl
```

The window accepts `.stl`, `.obj`, `.step`, `.stp`, native `.sc` and
`.solidcraft` Solidcraft designs, and projects (`.cc`, or an older `.camproj` file). A model goes through the
normal import command; a project goes through the normal open command.
An option's value is not treated as a file path.

More than one file, an unknown extension or a path that is not a file is
refused by name in a message (`open refused: ...`). The window
still starts with an empty project. This does not forward files to an
already running window. On macOS, passing the path to the binary works;
`open -a` file events are not supported by this startup argument path.

`camcraft-ui --read-only job.cc` opens the project read-only. Use it
for a shipped example, a released job or a reference copy on a shared
folder. You can make changes. Save does not write over the opened file:
it opens Save As. Choose a different path to write your own copy and
continue editing it. Choosing the opened file in Save As is refused.
The title bar says **(read-only)** until you save to a different file.
A model file is imported as usual, because an import makes a new
project. An agent gets the same result with the MCP tool `open_project` and `read_only: true`.

## Control a running window

Start CamCraft first. The `--ui` lane sends the same
[MCP tools](@/guide/automate/mcp.md) to that window. Each call runs on the
window's own document and undo history: changes appear there, and **Ctrl+Z**
undoes them. It never falls back to a separate headless document.

Use these command forms (not captured output):

```text
camcraft-cli --ui windows
camcraft-cli --ui [--window <pid|project>] call <tool> [<json-args>]
camcraft-cli --ui [--window <pid|project>] mcp
camcraft-cli --ui --help
```

`windows` lists process IDs, versions and open project paths from discovery
files. A crashed window can leave a stale file. With several windows,
choose one with `--window` and its process ID or open project path.
`call` takes an MCP tool name and an optional JSON object. It prints the
tool's answer. `mcp` bridges an agent's stdio MCP session to the window;
it does not start another document. `script` and `process` do not take `--ui`.

- No running window (or only stale or unproved link files): exit 3, with nothing run.
- Several windows without a selection, or invalid arguments: exit 2.
- A refused tool call: exit 1.
- A window busy with another command: exit 4. The link serves one client at a
  time. While an active command (such as a long `generate`) or an open
  `--ui mcp` session holds the link, a second `call` or `mcp` connection waits
  up to 5 seconds for the handshake, prints
  `is busy with another call (nothing ran)` with the window's process ID and
  project (or `an unsaved document`), and exits 4. Wait for the active call to
  finish and retry instead of restarting the window or deleting link files.
- A successful call: exit 0.

Discovery uses the current user's local link folder. Do not share its
files: they contain the connection token. `CAMCRAFT_UI_LINK_DIR` overrides
that folder. A window started with `CAMCRAFT_UI_LINK=off` has no link.

## Help and version

Use `camcraft-cli help` for the command list, or add `--help` to a command
to read its flags without running it. `camcraft-cli --ui --help` describes
the live-window lane. The older headless capture below shows the 0.18.0
usage screen, not the complete current command list.

```sh
$ camcraft-cli version
camcraft-cli 0.18.0 (boa_engine)
$ echo $?
0

$ camcraft-cli help        # prints the usage screen, exit 0
$ camcraft-cli             # the same screen, but exit 2 (no command given)
camcraft-cli - CamCraft headless batch lane (clean-room)

USAGE:
    camcraft-cli script   <job.js>
    camcraft-cli process  <job.cc> [-o <out.nc>] [--cps <name|file.cps>]
    camcraft-cli mcp      [--connect <host:port>]
    camcraft-cli help
    camcraft-cli version
...
A clean run prints its logs, then the last verb's JSON answer on
stdout; refusals print on stderr. A refused post also prints its
findings as one JSON line on stdout. Exit: 0 stood, 1 refused, 2 usage.
$ echo $?
2
```

## Generate and post a project

`process` loads a project (`.cc`, or an older `.camproj`), generates its toolpaths, runs the same checks
as Post, and, with `-o`, writes the NC program. With `-o`,
`--post-option <key=value>` overrides one option of the post script; repeat
it for more options.

```sh
$ camcraft-cli process examples/first-part.camproj -o scratch/first.nc
INFO camcraft_app::project::wire: project opened file=first-part.camproj bytes=157729
INFO camcraft_app::posting: NC program written file=first.nc bytes=5945 ops=3 lines=298 ms=137
{"gate":{"ok":true,"problems":[]},"held_by":[],"ok":true,"operations":[{"key":"Face1","kind":"Face","name":"Face1",...,"status":"ok","warnings":[]}, ...]}
$ echo $?
0
$ head -3 scratch/first.nc
%
O0001 (VMC 3-AXIS)
G21
```

Without `-o` it only generates and verifies, writing nothing (exit 0 here
too).

Pick the post with `--cps`: a built-in name (case-sensitive, as listed in
the error below) or the path of a `.cps` file.

```sh
$ camcraft-cli process examples/first-part.camproj -o scratch/h.nc --cps Haas
...NC program written file=h.nc bytes=5690 ops=3 lines=298...
$ echo $?
0
$ camcraft-cli process examples/first-part.camproj -o scratch/h2.nc --cps assets/posts/haas.cps
...NC program written file=h2.nc bytes=5690 ops=3 lines=298...
$ echo $?
0
```

## Export a sim job

A sim job is what a simulation needs for one setup: the part, the stock, the
workholding, the tools and the planned toolpath of each operation. It is a
`camcraft.sim-bundle.v1` directory.

```text
camcraft-cli sim-job <job.cc> [--setup <name>] -o <directory>
```

`--setup` names the setup, and is needed when the project has more than one.
The directory must be new or empty. The toolpaths must be generated and
current: `sim-job` does not generate. Exit: 0 written, 1 refused, 2 usage.

| File | Content |
|---|---|
| `setup.json` | the manifest, the work offset origin and, for a box or cylinder, the analytic stock |
| `tools.json` | the tools of the operations: kind, cutter, shank and holder, and the included point angle of a drill (`tip_angle_deg`) |
| `part.stl` | the part, turned as the setup holds it |
| `stock.stl` | the stock, when it is not an axis-square box or an upright cylinder |
| `workholding/NN.stl` | the fixtures of the setup and the machine table |
| `plan/NN.cl` | the cutter-centre path of each operation, in program order |

All lengths are millimeters in the setup frame, the Z heights of the plan
included. A program coordinate is a setup coordinate minus the origin of the
work offset.

`sim-job` writes nothing and names the reason when the job cannot state the
truth: a stale or missing toolpath, no stock or part, stock left by an
earlier setup, a tool other than an end, ball or bull mill or a pointed drill
(a spot drill, a flat-bottom drill, a tap and the other hole tools are
refused), a lathe, sheet, wire, tilted or rotary operation, a posted pattern, or a rotated or flipped
work offset. A job states geometry and paths. It is no proof that the program
is free of collisions.

## Run a script

`script` runs a JavaScript job (a `.js` or `.camscript` file) through the
`cam` verbs (typed in
`assets/scripts/cam.d.ts`; a runnable shape is `assets/scripts/example-batch.js`).
Every world change goes through the same undoable commands as the window.
`cam.log` writes to the log, and the script's last verb answer is printed as
JSON on stdout.

Import a model and a tool library (`scratch/import.js`):

```js
var m = cam.import("testdata/models/box.step", "box");
cam.log("imported", m.model, m.facets, "facets");
var t = cam.importTools("assets/tools/catalog.json", "add");
cam.log(t.summary);
cam.exportTools("scratch/tools-out.json");
```

```sh
$ camcraft-cli script scratch/import.js
imported
box
12
facets
imported 29 tools
{"path":"scratch/tools-out.json","tools":29}
$ echo $?
0
```

(`cam.log` prints each argument on its own line.) `importTools` takes the
mode `"add"`, `"update"` or `"replace"`, optional `holders`, optional
`format` (`"auto"`, `"camtools"`, `"pathpilot"` or `"hurco"`), and
optional `units` (`"mm"` or `"inch"`). `exportTools` also takes optional
`format` and `units` (or detects PathPilot `.csv` and Hurco `.TCM` from
the path extension). A Hurco `.TCM` export refuses a tool whose holder
states no gauge length (export such a tool to `.camtools`).
Read [Tools and tool libraries](@/guide/set-up/tools.md) before replacing a
library. That page explains the supported formats, tool numbers and
import refusals. Export a copy before a replacement when you need to
keep the current library.

Generate and post a project (`scratch/job.js`):

```js
var job = cam.load("examples/first-part.camproj");
cam.generate();
var out = cam.post({ to: "scratch/job.nc" });
cam.log("posted", out.lines, "lines");
cam.report();
```

```sh
$ camcraft-cli script scratch/job.js
INFO camcraft_app::posting: NC program written file=job.nc bytes=5945 ops=3 lines=298 ms=134
posted
298
lines
{"cut_mm":4515.31...,"document":"examples/first-part.camproj","minutes":5.93...,"operations":[...]}
$ echo $?
0
```

`cam.save()` with no path saves over the file that `cam.load` opened. It
refuses, and names the file, when that file on disk changed after the load
or the last save. For example, a second CamCraft window, a `git pull` or a
colleague in a shared folder wrote it. Save to a different path, or replace
the file with `cam.save(null, { overwrite: true })`.

## Exit codes

| Code | Meaning | Observed |
|---|---|---|
| 0 | stood: the run finished and, for `process`, verify passed | all runs above |
| 1 | refused or failed: a refused post, a missing file, an unknown post name, a script error | below |
| 2 | usage: no or unknown command, a missing argument, an unreadable script file, or `--ui` with several windows and no `--window` | below |
| 3 | `--ui` only: no running window answered (or link files are stale or unproved); nothing ran | live-window lane |
| 4 | `--ui` only: the window is busy with another call; nothing ran | live-window lane |

Refusals print on stderr, and a refused post writes no file. When the program
gate or a warning refuses the post, stdout also gets one JSON line:
`reason` (the text on stderr) and `findings`. Each finding has `op`, `move`,
`kind`, `message` and `blocks_post`, as the `verify` tool gives them; a gate
problem also has `gate_kind`. `kind` is `null` for a text of the post script.
A refusal with only a text, such as the ones below, prints no JSON.

With `-o`, the JSON answer of `process` has `post_findings`: the warnings of
the post that was written, which block nothing. In a job script, `cam.post`
returns them as `findings`, and the error of a refused `cam.post` has
`findings` too.

```sh
# posting a document with no operations (scratch/refuse.js: import box.step, then cam.post)
$ camcraft-cli script scratch/refuse.js
WARN camcraft_app::posting: NC program not written: no operations to post file=none.nc
camcraft-cli: post: no operations to post
$ echo $?
1
$ ls scratch/none.nc
ls: cannot access 'scratch/none.nc': No such file or directory

$ camcraft-cli process examples/first-part.camproj -o scratch/h.nc --cps haas
camcraft-cli: post: unknown built-in post 'haas' - names: Fanuc, Haas, Siemens 840D, Heidenhain, ...; or give a .cps file path
$ echo $?
1

$ camcraft-cli process missing.cc
camcraft-cli: load: I/O error: No such file or directory (os error 2)
$ echo $?
1

# a JavaScript throw, or a call to a verb that does not exist
$ camcraft-cli script scratch/throw.js
camcraft-cli: Error: x (unknown at :1:7)
$ echo $?
1

$ camcraft-cli bogus
camcraft-cli: unknown command "bogus" (try help)
$ echo $?
2
$ camcraft-cli script scratch/nofile.js
camcraft-cli: cannot read scratch/nofile.js: No such file or directory (os error 2)
$ echo $?
2
$ camcraft-cli script
camcraft-cli: script takes exactly one .js or .camscript file
$ echo $?
2
$ camcraft-cli process examples/first-part.camproj -o
camcraft-cli: -o needs a path
$ echo $?
2
```

The `script` argument line above shows the current text.

In a shell script, test the code, not the text: `camcraft-cli process job.cc -o out.nc || exit 1`.

## Install the agent skill

`camcraft-cli --skill <folder|claude|copilot> install` writes an AI agent
skill that teaches this command line: the lanes, the exit codes, examples
and the full help text. `folder` writes `SKILL.md` into the folder that
`--dir` names; `claude` writes `.claude/skills/camcraft-cli/SKILL.md` in the
current folder, or in the home folder with `--user`; `copilot` writes a
`.github/instructions/camcraft-cli.instructions.md` file. `--force` replaces
a skill file that is already there.

The install refuses a symbolic link at the folder you name or anywhere
below it, a dangling link and a Windows junction included, even with
`--force`. The diagnostic gives the path of the link. A symbolic link above
the named folder is allowed, such as `/tmp` on macOS. `--force` still
replaces a regular file.

## Check a posted program with camcraft-sim

`camcraft-sim` is a stand-alone program. `camcraft-sim check` reads a posted
G-code file back and judges it on the stock, the tools, the machine file and
the fixtures, without a window. Its exit code is 0 when each check ran and
passed (this needs `--start`), 1 for bad input, 2 when a check failed (each
finding names its NC line) and 3 when a check was not judged.

```sh
camcraft-sim check part.nc --stock -50,-50,-20,50,50,0 --tools T1=6 \
    --dialect linuxcnc --start 0,0,25
```

`--stock` and each `--fixture` take a box `x0,y0,z0,x1,y1,z1` in mm, in the
frame of the program's first work offset. `--tools` maps each tool number
to its diameter in mm, with optional words: `ball`, `probe`, `flute=<length>`,
`shank=<diameter>x<length>` and `holder=<diameter>x<length>`, for example
`T1=6,T2=10:ball,T3=8:flute=20:holder=40x50:shank=8x30,T4=6:probe`. The
spindle check fails each feed, arc or cycle move that cuts stock while the
spindle is stopped (no `M3` or `M4` since the start, an `M5` or a tool
change); with `--dialect haas`, a `G84` tapping cycle with a speed over
zero starts the spindle itself, so its moves turn the spindle, and the
spindle is stopped again after the cycle (a `G84` with no `S` word or `S0`,
and a `G74`, still count as cuts with the spindle stopped); `probe` marks a touch probe, which removes no stock, and exempts
that tool. A move with the spindle stopped that runs within about two stock
cells of material without a cut that the stock grid can show is named as not
judged. `--wcs G54=x,y,z`
gives the machine position of a work offset, one for each offset from G54
to G59. A check that needs the machine position of an offset that no
`--wcs` gives is named as not judged. `--cell <mm>` sets the cell of the
stock grid; without it the cell comes from the smallest tool.
`--passive-m 10,11` (or `M10,M11`) names machine M codes that move no
axis, such as a clamp or a door: each one is kept and moves nothing. A
code that the reader already knows (M0 to M9, M30, M88, M89) and M98 or
M99 are refused.

**Straight plunges.** The `entry` check reads each straight feed down into
the stock. It fails, by NC line, when the tool has no edge at its centre or
when the hole is deeper than the flute. State the tool with `center-cut` or
`no-center-cut` and with `flute=` in `--tools`, for example
`T1=10:flute=20:no-center-cut`; a `ball` tool needs no word. A plunge by a
tool that does not state them is named as not judged. So is a plunge at a
thin floor, a rim or a wall that the stock grid cannot tell from air, when
the tool could not make it; a smaller `--cell` reads closer. A plunge at an
indexed A, or after a cut at one, is not judged either.

A feed down that is not straight is read in one case only: it is steeper
than 30 degrees from level, and its tool states `no-center-cut` or neither
word. That is no ramp for such a tool, and it is no straight plunge. Where
it goes into material, or too near to it for the stock grid, it is named as
not judged, by NC line. A ramp of a few degrees and a G2 or G3 helix are
not read, and the PASS line of the check says so.

The check must know the position that a feed along Z starts from: X, Y and
Z. It knows none of the three before the first move without `--start`, and
after a G28, G30 or G53 move in a work offset with no `--wcs`. An axis is
known again after a G0 or G1 line in G90 that states it, and the position
is known when all three are. A feed along Z before that is named as not
judged, by NC line; give `--wcs` and `--start`, or state X, Y and Z in
rapids before the plunge. A touch probe (`probe`) that feeds straight into
material is named as not judged also, and needs no `center-cut` or `flute=`
word.

### Check against a sim job

```sh
camcraft-cli sim-job part.camproj --setup Setup1 -o part-job
camcraft-sim check part.nc --job part-job --dialect linuxcnc --start 0,0,25
```

With `--job` the stock, the tools, the fixtures and the work offset come from
the sim job of one setup, so `--stock`, `--tools` and `--fixture` are refused.
`--job` also takes the `.cc` or `.camproj` project itself, with `--setup` when
the project has several setups: the `camcraft-cli` in the same folder as
`camcraft-sim` writes the job to a temporary folder, which is removed.

The check refuses a program that uses another work offset than the job's, or
`G10`, `G52` or `G92`. It does not judge what the job does not state exactly,
and says so: a stock given as a mesh, a tool without a complete holder, and a
job with no fixtures or with a fixture list that is not complete (a machine
table with no fixture model is such a list). A fixture whose mesh is not
closed is judged as its bounding box.

A drill is cut with its point cone, through each peck of its canned cycle. A
rapid that goes straight up reads the drill with that cone, so backing out of
a hole is clear. Every other rapid reads the full diameter of the drill down to
its tip, so it can report material that the point would miss, for example a
rapid back down into a drilled hole. A stopped spindle that only touches a
drilled hole is not judged. A tool with no stated kind in `tools.json` is
judged as an end, ball or bull mill, and a note names it.

The `entry` check runs on a job too. A drill of the job cuts at its centre. The
job does not state this for a tool of another kind, so its straight plunge into
material is named as not judged.

A pass does **not** say that the program matches the planned toolpaths of the
job, or that it spares the part: neither is compared.

The older headless stock simulation of a CLFile is now `camcraft-sim cl`.
`camcraft-sim cl --help` and `camcraft-sim check --help` print the options
of each.

**Dialects.** `--dialect` is one of `rs274`, `linuxcnc`, `fanuc`, `haas`,
`tormach`, `grblhal`, `tinyg` or `carvera`, or `--post` takes it from a
post. These reader rules were added:

- A `P` on `G84` is the dwell at the bottom of the tapped hole in the
  FANUC dialect (in the milliseconds of its cycle P unit), the Tormach
  dialect and the LinuxCNC dialect (in seconds). The dwell is sticky over
  the series of holes, like the dwell of the other cycles, and a tap move
  does not change. Every other dialect still refuses `P` on `G84` by line.
  The `linuxcnc` name used to map to the plain `rs274` reader. So the
  LinuxCNC dialect reads the tap cycle that `linuxcnc.cps` writes, and the
  Tormach dialect reads back the tap output of `tormach.cps`.
- `G97` is read in the LinuxCNC, Tormach and FANUC dialects, where `S`
  stays in rpm, and refused by name in the others. `G92.1` is read in the
  RS-274/NGC, LinuxCNC, Tormach, grblHAL, TinyG and Carvera dialects and
  refused in the FANUC and Haas dialects. The reader checks `G92.1` against
  the other group 0 words and a block with two spindle mode words. `G96`,
  `G92`, `G92.2` and `G92.3` are refused by name. On Carvera, axis words on a
  reset block cause no move, and a reset block with an explicit motion code
  is refused. The preamble that the LinuxCNC post writes therefore reads
  back whole.

**An indexed A axis.** `--indexed-a +X` (or `-X` for the reversed sense)
states that the machine has an A axis about X through the work offset's Y0
Z0, as the 4th-axis operations of CamCraft do. An A word alone on a block
(G0, G1 or no motion code) turns the part and moves no tool point; G91 adds
to the index. A new index starts a new section. `--stock` states the stock
at A0. The moves cut at an A index other than 0 are judged on the stock and
the holder law in the part frame (a finding says, for example, "part frame,
A90"), and on the X, Y and Z travel at their program words. The fixtures and
the machine model are not judged on them, and an indexed section whose work
offset differs from the stock's in Y or Z is named as not judged in the stock
check. A block that has an A word beside X, Y or Z, an arc word, a tool
change, a plane, units or cutter compensation word, an arc or a canned cycle
at an index other than 0, or any B or C word, is refused by line.

**A URDF machine model.** `--machine <file.mch>` reads the machine file. When
that file states `kinematics.default.urdf`, the machine model is built from
the URDF file, which is read from the folder of the `.mch` file, and its
meshes from the folder of the URDF file. The loader takes box, cylinder,
sphere and STL or OBJ mesh links, converts metres to mm and radians to
degrees, and poses the model by axis letter. A missing, unreadable or
invalid URDF file or mesh refuses with exit 1 and never falls back to the
generated model; a `.mch` without `urdf` keeps the generated model. The
machine-part collision runs on the URDF bodies and judges each move as a
sweep, and a finding names the first contact point. The `travel` of the
machine file stays the program limit. A move past a URDF joint stop fails by
line as a mechanical limit, and nothing is clamped. A URDF limit that
disagrees with the machine file gives a note.

## Agent server

`camcraft-cli mcp` starts a Model Context Protocol server on stdio for an AI
agent; `--connect <host:port>` bridges to a running window started with
`--mcp-port`. It is not covered by the examples above.
