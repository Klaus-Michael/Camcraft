## #6331 - Doosan / DN Solutions Puma lathe post

**What was decided.** Add `assets/posts/doosan-puma-lathe.cps` as a clean-room
variant of the Fanuc lathe post with a Doosan Puma dialect layer, registered as
`"Doosan Puma Lathe"` in `LATHE_POSTS` and `BUILTINS`. Scope the first variant
to single-turret, two-axis (X/Z) Puma lathes on the main spindle in FANUC
G-code system A. Expose every required machine-file property (`gcodeSystem`,
`machineUnits`, `dpiMode`, `leastInputIncrement`, `tWordDigits`,
`spindlePWord`, `extendedOffsets`, `rigidTapOption`, `g76Format`, and model
optional M codes) through `declaredOptions` with an explicit `"unset"` default
so an unconfigured run refuses by name instead of guessing control parameters.
Emit plain ISO moves for turning/grooving, `G83` (with or without integer `Q`)
for axial drilling, `M29` + `G84` + `G80` in `G97`/`G98` for rigid tapping,
two-block `G76` with integer `P`/`Q`/`R` words for single-start threads, and
`G92` with integer `Q` start angles for multi-start threads. Refuse `BORE`,
`REAM`, `BACKBORE` (`G85` is out of first scope), multi-path, sub-spindle,
live-tool/C/Y/B-axis, polygon turning, `G34`-`G37`, through-tool coolant, and
eZ Guide i 4-digit G codes. Mark the machine support docs row as `drafted`
until a user runs an air cut and submits a Machine support report.

**Why.** Puma lathe controls depend on machine-specific FANUC parameters
(3401 DPI and G-code system, 3032 T-word digits, spindle P word, extended
offset count, rigid tap option, and PMC M-code tables). Guessing any of these
values risks wrong motion or control alarms. Building on the Fanuc lathe
dialect keeps the shared X-diameter, G18, G96/G97, and G99/G98 structure while
isolating Doosan-specific rules and refusals.

**What was considered and dropped.**
- Extending `doosan-dnm.cps` (mill post) or `tormach-lathe.cps`: dropped
  because Doosan mill M codes and PathPilot lathe words do not match FANUC
  Puma turning controls.
- Adding new Rust `.mch` schema fields for every Puma parameter in this PR:
  dropped to keep the change focused on the post dialect; `declaredOptions`
  provides typed, validated, no-default configuration in UI, CLI, MCP, and
  tests today.
- Emitting `G70`-`G75` roughing/grooving cycles or `G85` boring in the first
  scope: dropped per the issue specification; CamCraft's own verified path
  posts directly as `G00`/`G01`/`G02`/`G03`.

**Cost to change later.** Low. Future issues can bind `.mch` installation
fields directly to the same option readers, add `G70`-`G75` behind an explicit
option, or add multi-path/sub-spindle/live-tool support without breaking the
single-turret two-axis behavior.
