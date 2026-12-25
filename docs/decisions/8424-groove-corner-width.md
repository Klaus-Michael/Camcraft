## #8424 - a grooving blade's corner radius fits its blade

**What was decided.** The tool sanity law (`crates/tools/src/tool_sanity.rs`,
the `ToolKind::Groove` kind rule) refuses a grooving/parting blade:

- whose corner radius is more than half its width: "a grooving blade's
  corner radius 2 mm is more than half its 3 mm width";
- whose corner radius is more than half its height, the flute length:
  "a grooving blade's corner radius 0.75 mm is more than half its 1 mm
  height (flute length)".

A corner of exactly half the width (a full-radius blade) or exactly half
the height is accepted. The width rule speaks first. Both rules come after
the rule that the width is over 0 and under the diameter, and after the
general rule that the corner is at most half the diameter.

**Why.** The lathe stock field builds a blade as `LatheProfile::Blade
{ width, corner, height }` (`crates/sim/src/stock_sim/field_blade.rs`) and
refuses a corner over `0.5 * width.min(height)`. The app builds that
profile from the tool's `width`, `corner_r` and `flute_len`
(`crates/app/src/stock_sim_lathe.rs`, `profile_of`). The rack checked the
corner against half the diameter only, so a blade it accepted could not
be built later, and the tool failed deep in generation or the stock field.
The rack now uses the same limits as the blade outline, with the same
inclusive edge (`<=`). The rule reads only fields the rack already has, so
the height check is in this change, as the issue asks.

**No loss.** The change only adds refusals to one kind. A tool that main
refuses is still refused. The new rules come after every other rule of
`sanity_refusal`, so its words do not change either. Only the
indexable-body diameter rule (`indexable_diameter_refusal`) runs later. The shipped catalog blades (GT-0200,
GT-0300: corner 0, width 2 and 3, flute length 8) and every tracked
project and example that holds a blade pass.

**Every door.** All doors call the same law (`why_not_sane`, its project
load form, or its pitch-unknown form for machine tables). The Groove rule
does not depend on the held corner (dovetail only) or the unknown pitch
(thread mills only), so each door gives the same words: the rack
(`AddTool`), a tool edit (`ChangeTool`, MCP `edit_tool`), MCP `add_tool`,
the library parse and file import, and the project load. A saved project
that already holds such a blade is refused at load by tool name
("tool 'T1': a grooving blade's corner radius ..."). It does not crash.

**Limits.**
- A saved project with such a blade no longer opens. Before, it opened,
  and the blade then failed at generation or in the stock field. The fix
  is to set the corner to at most half the width in the file or the
  source library. There is no held-load path for the blade, as there is
  for a dovetail's corner. Such a blade never made a toolpath that the
  stock field could judge.
- Generation's own check of a grooving blade's corner in threading
  (`crates/motion/src/turning/thread.rs`) keeps its small tolerance
  (`revolve::HAIR`) over half the width. The rack is stricter by that
  tolerance, so a blade the rack accepts always passes there.
