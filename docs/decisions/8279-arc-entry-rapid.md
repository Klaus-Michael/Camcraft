## #8279 - The arc entry of a 2D Contour stops its rapid at the plunge height

**What was decided.** The arc entry beside a wall (`contour_entry::wall_arc`)
always ends its rapid at the plunge height above the stock top, and never
above the retract plane. The rest of the drop runs at the plunge feed. The
arc, its feed and its room check do not change. The guide says at which feed
the arc runs.

**Why.** Without carried stock, the rapid ended exactly on the stock top.
The start of the arc can be over the blank, so the tool arrived at rapid
speed with no clearance. #1559 fixed this for carried stock only. The
Plunge, Ramp and Helix entries already use the plunge height each time.

**Considered and dropped.**

- Stop higher only where the tool disc is over the stock. The application
  gives the generator no stock outline for a centre-cutting tool, so the
  test would say "over stock" each time there. The other entries do not make
  this distinction.
- Run the steep start of the arc at the plunge feed. The issue permits the
  cutting feed if the page says so. A second feed on the arc would split one
  G18 or G19 arc in two. The entry feed on the page already sets the feed of
  the arc.
- Use the feed-start height in place of the plunge height. The arc entry
  does not read that setting today. That is a different change.

**Effect.** Each arc entry feeds the plunge height (2 mm by default) more
than before, on each level. A plunge height of 0 gives the earlier path.
A saved 2D Contour with an Arc entry or an Arc transition reads Stale one
time (`stamp_8279`), so its old rapid is not posted. Each other operation,
and a plunge height of 0, keeps its stamp.

**Cost to change later.** Low: one expression, one test module, one scoped
stamp and one recorded path.
