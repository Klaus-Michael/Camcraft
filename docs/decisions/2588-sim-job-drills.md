## #2588 - drills in the sim job

**Decided.**

- `tools.json` gains the optional `kind` (`end_mill`, `ball_nose`,
  `bull_nose`, `drill`, the words of the project file) and the optional
  `tip_angle_deg`, the INCLUDED point angle of a drill. The loader of the
  bundle refuses by name: another kind word, a drill with no angle or with an
  angle not over 0 and under 180, an angle on a tool that is not a drill, and a
  kind that contradicts `corner_radius_mm`. A record with no `kind` loads as
  before.
- The export states the kind of each tool and allows a pointed drill. A spot
  drill stays refused: the app sweeps it by the same cone, but no kind word of
  the bundle states it. A flat-bottom drill, a tap and each other hole tool stay
  refused.
- The programmed point of a drill is the apex of its cone, and its flute,
  shank and stick-out are measured from there, as in the document.
- `check --job` cuts a drill with `Stock::simulate_drill`: the cone, then the
  full diameter up. A plain cone op would end at the top of the cone.
- A rapid of a drill that goes straight up (the same X and Y) is read with the
  cone. Every other rapid reads the full disc of the drill, which can only
  over-report. Without the exception each peck retract of a canned cycle is a
  false finding: the shipped first part had four.
- A stopped spindle proves a cut of a drill only on its axis (no flat bottom),
  as for a ball end. The holder, fixture and machine length laws read a drill
  as a cylinder of its diameter from the tip, which can only over-report.

**Dropped.** The full disc for every rapid of a drill (no drilled program could
pass). The cone for every rapid of a drill (it would also clear a rapid back
down into a hole, which needs no exception for the shipped posts' cycles). A
fifth kind word for spot drills. Reading an unstated kind as a refusal (it
would break bundles that loaded before).

**Cost to change later.** Small: the rapid rule is one line in
`crates/simview/src/check/stock.rs`, and the fields are optional.
