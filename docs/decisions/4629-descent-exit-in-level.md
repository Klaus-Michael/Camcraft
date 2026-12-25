## #4629 - Check the exit lead-out and entry feeds at depth against the level

**Decided.** The path-kernel entry stage holds each exit lead-out and each entry
feed at level depth (`entry::level::feeds_at_depth`: descent stretches at depth
plus any entry lead, including the flat circle of a helix) to the crossing law.
Neither may cross a cut made or planned or a stay-down link or entry feed
already made in the level. The check applies the walk crossing law
(`entry::level::crosses` over `entry::level::moves`: proper crossings plus
passes through a vertex or segment within `KERNEL_TOL` where the walk enters and
exits on opposite sides) rather than blocking above-level helix or ramp sweeps.

- `EntryPlanner::exit_in_level(last, region, cleared, level)` skips any
  lead-out arc that crosses a level move and tries the other side and smaller
  radii. When no clear arc fits, the tool retracts straight up with fallback
  `LEAD_OUT_CROSSES`. The default implementation lifts any crossing lead-out
  with the same fallback reason.
- `EntryPlanner::entry_in_level(first, region, cleared, e, level)` checks every
  candidate's `feeds_at_depth` (each descent stretch at depth and any entry lead)
  against `level` via `entry::level::check_entry`, skipping crossing candidates
  (for example trying the other hand of a helix or arc lead, or the next hole
  or column corner) and refusing with `DESCENT_CROSSES` when none clears (or
  when an asked helix's flat circle crosses on both hands). The default
  implementation applies the same `check_entry` check.
- `kit::run` records each entry's `feeds_at_depth` in the level's `links` so
  later stay-down links, entries, and the exit lead-out avoid crossing entry
  leads already made.
- Kept #4300 (`LEAD_CROSSES`, `cleared_of`) separate because #4300 is an
  unmerged P7 enhancement outside this bug fix.

**Why.** The verifier's crossing law checks feeds at shared depth. A helix or
ramp turns above the level until its end on the cut start, so checking its
entire 2D circle or slope refuses legal entries above dense rings. Checking only
feeds at level depth prevents same-depth crossings without rejecting safe helices
or ramps.

**Dropped.**
- Checking the whole 2D helix circle or ramp projection above the level, which
  falsely refuses safe helices next to neighboring cut rings.
- Refusing an exit when every lead-out arc crosses, because a straight-up retract
  is always safe.
- Pulling in #4300's `LEAD_CROSSES` and `cleared_of` changes, which belong to a
  separate enhancement issue.

**Cost to change.** `entry_in_level` and `exit_in_level` have provided defaults on
`EntryPlanner`, so existing stand-in planners continue to compile and are held to
the check automatically.
