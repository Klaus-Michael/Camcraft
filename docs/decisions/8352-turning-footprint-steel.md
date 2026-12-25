## #8352 - a turning tool's cutting footprint against the workholding, on every move

**What was decided.** The post gate (`fixture_struck::op_hits`) and
generation now judge the turning tool's cutting footprint on every move
of a turning op against the setup's fixtures. The footprint is the box
that the pick-link law (`turning_pick_steel::tool_bands`) already reads:
the nose box (plus and minus one nose radius about the nose-centre path
point); a boring bar's head and shank; and, on every other lathe tool,
the insert (`diameter`, `flute_len`), the shank (`shank_d`,
`shank_len`) and the holder cylinder (`holder_d`, `holder_len`)
standing up from the nose centre, as the upright tool law models them. Steel that turns with the part
is read as its revolved envelope. Steel declared fixed is read where it
stands. The check runs with or without a modelled holder body, because
the body law leaves the insert zone out. Its hits join the upright tool
law's hits and never remove one. A move that leaves the turning plane is
refused by name.

**Why.** The path point of a turning insert is the nose centre. The
upright tool law starts at that point, so jaws that end in the band one
nose radius below it were not seen (0.1 to 0.7 mm into the jaws posted).
Steel that turns with the part was judged only where the model has it,
so a block at another angle about the spindle passed, although it sweeps
through the tool's plane on each turn. Reusing the pick-link law's
footprint and the holder law's revolved reading (`read` and `meets`)
adds no new geometry. These laws are already reviewed and exact for a
straight tip motion.

The insert and shank bands (review of the first head) close the issue's
second gap for the whole tool, not only the nose: a 1-2-3 block from
r 29 or r 31 that turns with the part was refused only on the tool's
side, because the upright law reads the insert and the shank but does
not revolve the steel. With the bands it is refused on all four sides.
The five lathe catalog jobs, each with a 3-jaw chuck ending 4 or 5 mm
below the part, still post with no hit.

The holder cylinder (`holder_d`, `holder_len`) above the shank is a
third band, by the same reasoning: the upright law reads it, so steel
that turns with the part must meet it at any angle too.

**A footprint that cannot be built is refused at generation.** If the
field's lathe profile refuses a tool (for example a grooving blade whose
corner is over half its width), generation refuses the op by name
(`GenError::Invalid`) rather than dropping the footprint's hits. The
doors' own blade rule is #8424's, so this is a backstop for a rack rule
and the profile that drift apart. Its pin opens the catalog
groove-part-off job unchanged and sets the blade's corner in the world,
past every door, so it holds with #8424 merged first or second.

**What this does not see.** A tool with no modelled body is judged as
the upright cylinder that the upright tool law reads: the insert, the
shank and the holder standing up from the nose centre along the spindle
axis. A real shank or holder lies radially, on any orientation. Such a
body near the jaws is not seen here, as it is not seen on main: for
example an orientation that puts the body on the chuck side, or a
part-off holder block wider than its blade. That is outside this issue.
The fix is to model the holder body, which the #1037 body law already
judges against revolved steel; the exact insert outline (#892) follows.

**Considered and dropped.**
- An insert band lying radially (stations +-`diameter/2`, radial
  0..`flute_len`). It does not match the upright law, which stands the
  insert and shank up from the nose centre along the spindle axis; it
  would also make every turning jaw within 8 mm of a shoulder a hit.
- The exact insert outline (#892) for the body band. The box matches
  the upright law's cylinder with its corners (at most 3.3 mm wider
  across the diagonal), which is the safe direction.
- An exact nose circle (a stack of thin bands) in place of the nose box.
  The box is conservative by at most `r (1 - 1/sqrt 2)` at its corners
  (0.23 mm for a 0.8 mm nose). It gives the issue's expected results,
  and it is the footprint that the pick-link law already uses.
- Reusing the holder law's side reading (`sided_pieces`). It refuses a
  path that runs more than 2.5 mm past centre. The footprint box is
  symmetric about the path point, so the path's own signed meridian is
  read as is (side +1). This adds no new refusal for a facing pass past
  centre.
- Judging a tool that is not turning steel (no lathe profile). That tool
  has no lathe footprint to read, so it stays with the upright tool law.

**Cost to change later.** Low. The law is one function
(`turning_pick_steel::footprint_hits`) with two callers. A finer
footprint (an exact nose circle, the insert's full outline) only changes
`tool_bands`.
