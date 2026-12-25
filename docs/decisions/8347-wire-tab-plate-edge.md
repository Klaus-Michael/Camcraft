## #8347 - a wire tab on steel that the kerf and the plate edge cut off holds nothing

**What was decided.** The hold law reads a tabbed wire cut's main cut
against the clamped plate, not against the main cut's own outline. The
clamped plate is the steel the WHOLE path (main cut and tab cut-off)
leaves that reaches past the convex hull of the whole path's kerf. A piece
the main cut leaves is held only if it shares material with that plate;
otherwise the main cut frees it. The finding is the one that exists, "the
tabs do not hold it", and it refuses the post as before.

**Why.** Before, a piece counted as freed only when it lay inside the main
cut's own filled outline. The tab gap keeps that outline open, so a punch
whose kerf runs off the plate edge on both sides of its tab was "held" by a
sliver of steel that nothing joins to the clamped plate. Reading the whole
path's closed outline instead is not enough either: a punch with its tab at
the floor of a notch facing the plate edge keeps a plug of steel in the
notch, bounded only by kerf and plate edge. The plug lies outside the whole
outline, so "outside the outline" does not mean "joined to the plate".
Steel that the cut and the edge leave wholly inside the hull of the kerf -
the sliver, the plug - is a loose scrap. The plate is clamped away from the
cut, so the steel that reaches past the hull is what holds.

The new law never passes what the old one flagged: a piece inside the main
cut's filled outline lies inside the whole path's outline, which lies
inside the hull, and the plate lies outside the whole outline, so that
piece shares nothing with the plate. A plate that the kerf splits in two
halves past the cut keeps both halves as plate.

**Limits (not judged).**
- *The holding ligament's width.* Steel just past the kerf's reach counts
  as plate, however thin. On the issue's numbers (punch side at Y-10, kerf
  to Y-10.33), a plate edge at 0.35 mm leaves a 0.02 mm strip. The strip
  lies past the hull, so it holds the punch and the program posts. The
  spark gap alone would erode it on the machine. A minimum strip width is a
  follow-up.
- *Clamping inside the hull.* Steel the cut leaves wholly inside the hull
  of the kerf is never plate, even if it is clamped there. Such a cut is
  refused (fails safe).
- *Every piece past the hull is assumed clamped.* The law cannot see the
  clamps. Any piece of steel that reaches past the hull of the kerf by
  more than the area tolerance counts as plate, whatever its size and
  whether or not anything holds it. Known misses it leaves, each a loose
  piece that reads as clamped, and each also passed by main:
  - a near-net rectangular blank whose edge strip the kerf and the
    lead-in cut off at both ends (a strip 0.2 to 0.6 mm wide beside the
    punch, the blank's other edges inside the kerf band);
  - a large round blank's rim bulge: a rim that passes through the kerf at
    both ends of a side and bulges past it in between (it needs a rim
    within about one kerf width of the punch's corners);
  - thin strips that the kerf cuts off at both ends.
  A tab on such a piece reads as held and the program posts.
- On a punch cut, a freed piece that holds none of the product is worded as a loose scrap
  piece, not "the tabs do not hold it": the product is held, but the
  scrap drops loose. A die cut keeps the one wording: its freed slug holds
  none of the part either, so scrap cannot be told from the slug. The post is
  refused all the same (fails safe).
- The cut-off's later moves change the verdict only through the hull. A
  generated cut-off crosses the tab inside the main cut's hull, so the law
  reads the same with the main cut's kerf alone.

**Considered and dropped.** (1) Treat only the largest piece as the clamped
plate: wrong where the kerf splits the plate frame in two clamped halves.
(2) Test whether a piece touches the stock's outer edge: the sliver and the
plug touch the edge too. (3) A piece outside the whole path's filled outline
is plate (the first version of this fix): misses the notch plug.

**Cost to change later.** Two functions (`plate_at` and `scan` in
`crates/sim/src/verify/wire/slug.rs`); the pins are
`a_tab_on_a_sliver_cut_off_from_the_plate_holds_nothing`,
`a_tab_on_a_plug_left_in_a_dent_holds_nothing` and
`a_tab_on_either_half_of_a_split_plate_holds` and
`a_loose_scrap_piece_is_named_as_scrap` (sim), and
`a_tab_whose_kerf_runs_off_the_plate_edge_refuses_the_post` and
`a_tab_on_a_plug_left_in_a_notch_refuses_the_post` (app).
