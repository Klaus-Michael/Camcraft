## #8795 - A stay-down arc of a 2D Contour feeds back only where the levels above cut

**Decided:** The arc between two levels (`contour_link::push_stay`) needs a second proof for its lead chord. The chord must stay in the lead room, as before. Now the levels above must also have cut it to at most one stepdown over the feed. The new module `contour_way_cut` holds this law.

- The law reads the path so far. A point of the chord is good where it lies on the centre line of an earlier cut (within the slack of the lead room, 0.005 mm at most). In the other places the full tool disc must be proved open, by the proofs that the ring dives already use.
- The proof is a part of the search of the arc. Where the first chord is too long, the search takes a smaller radius, down to the quarter arc of the level. So the arc often stays, with a shorter chord.
- Where no arc fits, the contour does what it did for a blocked lead room: it plunges at the seam, one step deep, or it ramps along the ring for a tool that is not centre-cutting. The note names the uncut stock.

**Why:** The last level can be thinner than the stepdown. Its arc then has another chord than the arcs above. In a corner that Blend turns rounded, that chord met stock up to Top Z: 8, 12 and 16 mm deep in one feed at a stepdown of 4 mm, and no note named it.

**Considered and dropped:**

- The law of the keep-down pass link (`contour_pass_floor::cut_above`): it wants an earlier feed with the same two ends. A thin last level has another chord on each ring, also where the ring itself cut that way. Correct arcs would become plunges.
- The disc proof (`plunge_law::disc_cleared`) alone: it keeps a margin in the tool radius, so a single cut proves its own line only where the numbers agree exactly. A ring at an angle would lose its arc.
- A check only for rings with a rounded corner: the reason is the uncut stock, not the corner.
- A refusal of the operation: a correct path exists.

**Stamp:** A saved Auto or Keep down contour with the arc as its transition reads Stale one time (`stamp_8795`). This also marks a ring where the chord was correct, because the parameters do not show the ring. Each other contour keeps its stamp.

**Cost to change later:** One module, one condition in `push_stay` and one scoped salt. No stored field, no project format and no parameter changes.
