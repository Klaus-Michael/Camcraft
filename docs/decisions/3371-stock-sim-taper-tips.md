## #3371 - Stock sim: the column engine cuts a flat- or ball-tip taper (first slice)

**What was decided.** The first slice of #3371 covers the taper family
with a flat or a ball tip in the column engine. The tool is the union of
convex atoms on one axis: a flat face, a corner arc tangent to it, and
the flank cone tangent to the arc out to the tool radius
(`stock_sim::TaperTip`, `dexel_tip`, the `Atom::Tip` arm of
`dexel_arc`). Straight moves, XY arcs (true arc, as #402) and XZ / YZ
arcs (their 3-D chords, as every column atom) are cut. The plan
(`stock_sim_plan::taper_tip`) reads the tip form, the rest grid ahead of
an operation (`rest::ahead`) sweeps the same tip, and the rest digest
hashes the tip form and the tip diameter. The field engine refuses a
tapered tip by name (`FIELD_TIP_REFUSAL`) until a second PR gives it the
same solid; no operation door is opened (#3374 stays blocked).

**Why.**
- *The `SimOp` pair law, not a new field.* `cone` and `corner` both set
  states a tip (`ball` set: a ball of radius `corner`; clear: a flat face
  of radius `corner`). `check_ops` refused that pair before, so no caller
  sent it, and every old atom keeps its fields and its arm. A new field
  would touch 164 `SimOp` literals in 82 files. The cost: a flat tip
  with a rounded corner cannot be stated by the pair, so the plan
  refuses it by name; the atom itself (`TaperTip`) already holds a face
  and a corner together, so only the carrier has to grow.
- *One search for every convex atom.* The tip's profile is convex and
  nondecreasing in the distance from the axis, so the bull nose's search
  (window ends, the XY-nearest instant, the profile edges, a golden
  section) holds unchanged, and a search only ever stops at or above the
  true bottom.
- *Bounds (point 3).* The arc and the flank are read in closed form,
  never through chords, so the inner bound (the rest a later operation
  reads) and the outer bound (what the gouge verdict must see) are the
  same solid apart from the search floor (pinned within 1e-9 mm of a
  dense scan). They part only for a concave arc (a cove), which is the
  form-mill slice. The carried history's side rays keep the pointed cone,
  which lies inside the tip tool: the inner bound, the safe side.
- *The field engine refuses* rather than cut the pointed cone it would
  otherwise cut: a refusal is visible, a wrong picture is not.

**The arc search's tip splits (review of PR #7670).** `dexel_arc`
splits each arc piece at the face edge and the tangent circle, as it
splits the bull nose at its flat's edge. Past the distance's bend
(`dist_bend`) the distance is concave in the travel angle, so the bottom
is linear over the face and concave over the flank; the splits keep those
two regions out of the arc's piece. No geometry was found where the
sampled piece search (8 samples, then a golden section) needs them:
- in Rust, random columns (ball and flat tips, 0.5 to 35 degrees a side,
  helices both ways, columns put near the face edge and the tangent
  circle) stand at the dense scan's minimum: 60,000 with the splits and
  120,000 without them;
- an emulation of the same search found no column where the result
  changes, on about 500,000 columns built to be hard. These were columns
  beside the arc with the whole circle in reach, and columns near the
  arc's centre with the arc radius at an edge, where the bottom is convex
  on the arc and concave on the flank. Removing every split, `dist_bend`
  included, changed nothing either.

A partial reason: on one side of the column's bearing the distance only
grows, and where the bottom is linear-then-concave with a higher far end,
its maximum lies at or past the middle of that stretch, so the golden
section keeps the side with the minimum. This is not a proof for the arc
region (convex profile on a concave distance), which the bull nose has
too. So the splits stay as the law's guarantee. The result is pinned by
`helical_arcs_near_the_tip_edges_miss_no_minimum`: 480 columns near both
edges, none above the dense scan of the true arc.

**Considered and dropped.**
- A new `SimOp` field for the tip: right in the long run (a meridian
  needs it), but a 164-literal sweep for no change of behaviour.
- The rest grid keeping the pointed cone: also an inner bound, but the
  rest grid's own law is to sweep what the program sim sweeps.
- Both engines in one PR: the field engine needs a revolved distance, an
  arc arm, a sweep arm, a ray arm and a twin refusal in files close to
  400 lines; it is a stand-alone second PR.

**How a later slice adds concave arcs (form mills).** A meridian is a
list of atoms on one axis; the column cut of the tool is the minimum of
the atoms' column cuts (a union), and each convex atom keeps this
search. A concave arc gets two profiles: its chord polygon from outside
(the outer bound, read by the gouge verdict) and from inside (the inner
bound, read by the rest grid and the carried stock), with the chord
count set so they differ by at most the sag limit. `Atom::Tip` becomes
one case of that list, and the carrier grows a meridian field.

**Cost to change later.** Replacing the pair law with a field touches
the `SimOp` literals once and `TaperTip::of`; the atom and its tests stay.
