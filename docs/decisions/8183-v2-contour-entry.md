## #8183 - V2 2D Contour: the Ramp and the Helix entry and level transition

**Decided.** Under DEBUGGING V2 PATHS, 2D Contour plans the Ramp and the
Helix entry and the Ramp and the Helix level transition. Each is the kernel
entry stage (`pathkernel::entry`) on the contour recipe, proved in the
material that the earlier passes cleared. The Arc entry and the Arc level
transition stay refused by name: "does not plan an arc entry / an arc level
transition yet: no kernel stage proves an arc ramp". The kernel's arc lead
(`EntryKind::ArcLead`) is an entry from the air, not a ramp down an arc.

| Part | Decision | Reason |
|---|---|---|
| Which lap | The entry is planned for the first lap of each level only; each later lap keeps the plunge at `lap.plunge()` | The old planner's meaning (`motion/src/entry.rs`, `Entry3D`): how the cutter first meets the material of a level. The finish stage proves each later start in cleared material. |
| Recipe input | `ContourRecipe::entry: Option<ContourEntry>` (the stage and the user's choice); `ContourPlan::entry: Option<Entry>` | `None` is the plan of before, byte for byte: each caller that does not ask keeps its output. |
| First cut | The lead in of the first lap from its start (the lap when it has no lead), cut where it leaves the swept region | The lead in ends on the lap, in the leave, outside the swept region and outside the tool-centre room at the leave. A ramp walks its first cut, so a ramp along the whole lead in never fits; along the cleared part it does. A helix reads only the start and the direction there, which do not change. |
| Room of the stage | `region(selection, side, bounds, plane, tool, leave)`, no cleared column (`Region::empty()`) | The tool-centre room that keeps the leave off the wall. A cleared column would give a straight descent where a ramp or a helix was asked, with no fallback named. |
| Proof | Each point and each stretch of the entry (its last approach point, its descent, its lead) lies in the swept region grown by the stage's `ROOM_TOL`; the entry ends at the start of the lead in, at the level. Else `RECIPE_CONTOUR_ENTRY_UNCLEARED` or `RECIPE_CONTOUR_ENTRY_OFF_LEAD` | The stage proves the room at the leave; only the swept region proves that no stock stands there (a core left in the middle, for example). |
| Start of the lead in | The first lap must have a plunge place (`lap.plunge()`), else `RECIPE_CONTOUR_ENTRY_UNCLEARED` | The entry ends there: it must be in cleared material, as the plunge must. |
| Fallback | A fallback of the stage (an asked ramp that does not fit, flown as a helix) stays a named fallback of the plan; the V2 contour refuses it by name ("cannot plan the ramp entry at Z...: only the helix fits") | Law 4: never a silent fallback. An asked helix that does not fit is refused by the stage by name (`HELIX_NO_ROOM`, `HELIX_CORE`), never a smaller one or a plunge. |
| Kind of each level | The first level: `entry`; each later level: `links.arm(entry)` | As `Links::arm` reads it for the old planner. |
| Angle | Ramp: the default ramp angle (3 deg) for the first entry, `links.ramp_angle` for a Ramp transition. Helix: one turn for each tool diameter of drop (one turn at least) on the first level; `links.helix_pitch` on a later level when it is above 0 | As the old planner reads them (`contour_wall_ramp.rs`, `contour_step.rs`, the doc of `Links::helix_pitch`). A value that the kernel refuses is refused by name; the old planner's quiet default for a bad angle is not copied. |
| Radius | `helix_radius` (validate holds it positive); none falls to the kernel's half of the tool radius | |
| Heights | In the depth units of the level: top = the level before (the stock top for the first level) less the level; clearance 0; retract = the retract plane above the level, at least the top | The descent starts at the top of the material of the level. |
| Moves | From the level link (or the retract plane for the first level) down to the start of the descent; the descent at the plunge feed; the lead of the helix (its flat circle) at the cut feed; then the lap as before. The tool never moves up: a descent point above where the tool stands is flown at that height | A helix starts on a whole number of half turns at or above the top; above the level before, the column of the swept region is cleared too. A keep-down link to a higher point would lift (`NOT_PROVED`); flying at the tool height keeps it down. |

**Dropped.** The descent as exact G2/G3 helix arcs: the sampled descent
is proved at the chord tolerance, and the arc form waits for the kernel
emitter (`kernel_emit`) on this path. One full turn of the helix over the
whole drop of a level: the old planner's law is one turn for each tool
diameter of drop. The ramp over the whole lead in: it never fits (above).

**Laws.**
- `pathkernel` laws `contour_entry::*`: an asked helix and an asked ramp
  plan on a roughed round pocket, in the swept region, from the top down,
  ending at the start of the lead in; a helix that does not fit is refused
  by `HELIX_NO_ROOM` (a smaller one fits); a helix through a core that no
  pass cleared is refused by `RECIPE_CONTOUR_ENTRY_UNCLEARED` while a ramp
  plans there; no entry asked gives the plan of before.
- `machining2d::contour_v2::entry_tests::*`: the Helix and the Ramp entry,
  and the Helix and the Ramp transition on two levels (retract and keep
  down; the ramp no steeper than its angle), plan with no rapid below the
  retract plane, no plunge into material, each descent move in the swept
  ring; a helix wider than the swept room is refused by name.
- `view_prefs::planner_compare::entry`: the Ramp and the Helix entry plan
  on both planners; the V2 path has no gouge on the floor or in the descent
  and no plunge below the top of the cut.

**Cost to change later.** Low: the kernel part is one module
(`recipe_contour/entry.rs`), the motion part one module
(`contour_v2_entry.rs`). An arc ramp is a new kernel stage and one arm.
