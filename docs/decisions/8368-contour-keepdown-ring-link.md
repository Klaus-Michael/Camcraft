## #8368 - 2D Contour pass link Keep down: never deeper than one stepdown below the levels above

**What was decided.** A keep-down ring-to-ring feed of 2D Contour now has
one more proof (`contour_pass_floor::cut_above`): the stock over the
straight feed is at most one stepdown thick. That holds on the path's
first level (the drop from the entry top is at most the stock carried
over Top Z plus one stepdown, as deep as that level's own rings), or when
the path already fed the same way (same ends in XY, same direction, a
level straight feed) at a plane at most one stepdown above.

Where that proof fails, the link lifts by the existing hop template and
dives straight down at the next ring's lead-in `e2`
(`contour_pass_floor::lifted_dive`, the plain `ring_dive` with the #6254
stand-in note for the asked entry). It does not hand the ring to the
asked entry (the arc or the arm) and its substituted dive. The dive is
posted only where `plunge_law::disc_cleared` proves that the path has
cleared the full tool disc at `e2` down to one stepdown above the level,
so the plunge meets at most one stepdown of stock. Where it is not
proved, the operation is refused by name
(`approach::KEEP_DOWN_DIVE_REFUSAL`). The link tally names the lift:
"staying down would have fed through stock that the level above did not
cut on that way". The law sits in `contour_link::ring_link`, so it holds
for the region contour and for the avoid/whole-model contour paths that
call the same function.

A lower level's stand-in axial dive on the bore side (`contour_bore`'s
`sub`: the asked arm or arc did not fit, for example "the arc's lead room
is blocked") now lands only in a column the level above opened
(`contour_pass_floor::opened_dive`). It keeps the room's point
(`descent_dive::dive_point`, as before) where the path cleared the full
tool disc there down to the level above: `plunge_law::disc_cleared`, or an
earlier non-rapid move of the path that ended on that very axis at or
below the level above (an earlier dive there). Else it dives at the
lead-in's start `e2`, where that is proved. Else the operation is refused
by name (`approach::CONTOUR_DIVE_REFUSAL`, in `approach::refusal`'s list,
so the user sees the note). The path's first engagement asks no proof (the
stock there is the first level's). The point reaches the dive through
`descent_dive::substituted_dive_at`; `substituted_dive` and `dive_point`
are unchanged for every other caller. The rapid still stops over the
column's own top (`column_top`): the level above at `e2` and at a dived
axis, the entry top elsewhere.

**Why.** With the Arc transition the first level lifted on the
ring-to-ring way (its proof failed against that level's dive), but the
second level stayed down on the same way: an 8 mm feed with a 4 mm
stepdown (10 mm with stepdown 5), with no note. The proof read the room
and the planned cuts at its own plane only, never the stock above it.

The first version of this change only lifted and then let the asked entry
engage the ring. A stock simulation showed that this is not enough:
- the arc's fallback dive point (`descent_dive::dive_point`) is picked
  against the certified room, not against the stock this path left, and
  it plunged 20 to 28 mm through a sliver beside the ring that main's
  (too deep) link feed had cleared;
- an Arc transition on a lifted ring descends through a lane that the
  level above did not open (the #8267 defect), up to 5.2 mm on a 4 mm
  stepdown, in stock that main never cut;
- with stock carried above Top Z every link lifted, and the replacement
  entries cut deeper than anything main cut.
Every entry of a ring one level up landed at `e2` (the lead or the ring
starts there), so the disc at `e2` is the column the levels above opened.

The thin last level (stepdown 5, Bottom Z 16) showed the stand-in dive
problem without the link: the room's point (3.45, 25.5) stood 0.45 mm into
the web beside the ring, which no level above cut on this path, so the
plunge met 20.5 mm of stock (24 mm under 9 mm carried). On main the
too-deep link feed had cleared that sliver first.

**What is proved, and what is not.** A posted keep-down feed meets at most
one stepdown of stock over its way (the first level: the carried stock
plus one stepdown). A lifted link's dive meets at most one stepdown of
stock over the full tool disc at `e2`. A lower level's stand-in dive on
the bore side meets at most the stock between the level above and its
own plane. Nothing here proves the other descents of the path: the
bore side's own Plunge arm at the floor's room, the pocket ladders'
`substituted_dive`, and `dive_point` in general still read the certified
room and not the stock (see the PR). The measurement is a height-grid
simulation over 7000 generated configurations, not a proof over all
inputs.

**Considered and dropped.**
- A height model of the stock under the link (the issue probe's grid):
  general, but costs a stock model per link in the generator; the exact
  way match covers the planned case (a contour ring's ends are the same at
  each level).
- Allow the drop below any cut that crosses the way: a partial crossing
  leaves stock at full height beside it.
- Lift and let the asked entry engage the ring: see "Why".
- Refuse the operation on every lift: the dive at an opened `e2` is a
  legal, known motion; a refusal would stop a job that it finishes.
- A guard in the bore side's caller around `substituted_dive`: that
  function picks the point again, so a guard there does not move the
  dive (the trial turned the plunge into an 18 mm rapid cut).
- Prove the stand-in dive by the swept discs only: an earlier dive's own
  disc at its bottom is not a swept segment, so every lower level that
  dived on the axis its level above dived on was refused (96 of 7000
  configurations, each where main's plunge met one stepdown or less).
- Make `dive_point` itself read the stock: it serves the pocket ladders
  too, which carry no level-above plane; that is a wider change than
  this issue.

**Cost to change later.** Local: three functions and two calls. A later
stock-model proof can replace `cut_above` without changing its callers;
once `dive_point` reads the stock, a lifted ring could take the asked
entry again.

**Saved paths (the #3704 law).** The fix moves the path on unchanged
inputs, so `stamp_8368` makes each cache that it can change read Stale
once, whether it was made before or after #8284. The scope is read from
the code that moved: `cut_above` and `lifted_dive` run only under the pass
link Keep down; `opened_dive` runs only on the bore side, which a 2D
Contour takes where its side is Inside, where Auto resolves to Inside (a
model pick's fill ratio, a sketch chain's nesting) or where a chain row
sets Inside. So the salt is written for a 2D Contour with pass link Keep
down, a side other than Outside, or a chain row set to Inside. An Outside
contour without those keeps its stamp, as does every other kind. A
head-vs-main sweep of the motion generator (129,600 cases, every
transition) found every case whose moves changed inside that scope.
- Dropped: a salt on every 2D Contour (simple, but it stales Outside
  contours that cannot change).
- Dropped: resolve Auto, or count the levels, in the stamp. Both need the
  model and the stock heights, and a wrong reading would leave a changed
  path at `Ok`. Over-stamping is the safe error.
