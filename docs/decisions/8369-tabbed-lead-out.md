## #8369 - a tabbed level drops the leads that ran through full-height stock

**Chosen.** On a tabbed level of the 2D Contour a lead stays only where
each level above cut it too. The lead-out of a tabbed level starts beside a
tab, where no whole level leaves the ring, so it is dropped: the tool lifts
off the wall there, as it does at each other tab. The lead-in is dropped
only when the whole levels of that ring start at another point (a ring that
shares its levels with another ring, #3453): the tool then goes down on the
ring, which the level above cut. Each dropped lead has a note on the
operation. A ring whose first level is tabbed keeps its leads, because each
level then cuts them one stepdown deeper.

**Why.** The lead-out cut 12 mm deep at a stepdown of 4 mm (the input of
the issue), and 60 of 120 more inputs did the same (read with the arc transition). The issue
names the lead-out only; the lead-in had the same fault. The rule needs no
new number and no new geometry: it compares the start of the tabbed level
with the start of the whole level.

**Dropped.**
- To refuse the operation: a contour with tabs and a lead is a usual job,
  and a safe path exists.
- To cut the lead-out in steps, one for each level above: more plunges
  beside the wall, for a mark at a tab that is cut off by hand anyway.
- To start and end the whole levels beside the last tab: it moves the seam
  of each level, and a ring that shares its levels must keep its seam.

**Moved readings.** A tabbed 2D Contour with a lead. A cache made before
reads Stale once (`stamp_8369`). A contour without tabs is unchanged.

**Not covered.** The fit of the tabs (`tab_bridge`, `tab_clear`) still
counts the leads that a tabbed level drops. It reads less material beside a
tab than there is, never more: a note can name a smaller width, and a loop
can be held that would hold its tab now. The arc level transition of a contour cuts deeper than the
stepdown for a different cause (#8267, #8367).

**Cost to change later.** Low: one file (`machining2d/tab_leads.rs`) and
its test (`entry_links/contour_tab_lead_depth.rs`).

**The gate of `3032a7d921`.** Two steps were red, each on an expected
change. `examples/first-router-part.nc` has the fault too: its lead-out
`G3 X176 Y94.991 Z-12` ran beside a tab, and the program loses that move
only. The test `a_picked_outline_cut_under_the_tab_top_carries_its_tabs`
wanted no note that starts with "tabs:"; it now wants the lead-out note and
no other one.

**Rework of the review of `05bc72280e`.** With the level link Keep down a
whole level that the tool reaches by staying down starts at the seam, but it
cuts no lead-in. The start was noted all the same, so the first tabbed level
kept its lead-in and cut the stock of each such level: 8 mm, and 20 mm with
Bottom Z 9.5, for a stepdown of 4 mm. Now such a level forgets the start
(`WholeStarts::stayed`), and the tabbed level drops the lead-in with its
note. The test has each level link and leads that are longer than the tool.
The test of #3678 on the stay-down ramp held the old entry, a dive of 4.5 mm
at the start of that lead-in; it now holds the dive on the ring, 2.7 mm.

**Rework of the review of `16b2b5df59`.** On an L-shape the room law refused
the lead-in of the whole levels, but the start was noted all the same. The
tabbed level started there too, kept its lead-in, and cut 12 mm (24 mm with
Bottom Z 9.5) for a stepdown of 4 mm. Now a note is written only where a
lead-in is posted (`CutLeads::cut`), with its level, its start and its entry
point. A tabbed level keeps its lead-in only when the level directly above
posted the same one. A level that stays down, that is blocked by a "Do not
touch" part, that has its lead refused, or that is not cut leaves no note:
the lead below is then dropped, which is the safe side. `stayed` is gone.

**Reviews of `8010c3b10f`.** With a picked start, tabs and Keep down, a
Perpendicular lead was refused with "no lead-in fits the legal cutter region
there". The lead fits; the rule had dropped it before the check of the pick
read it. The check now reads the lead first, as the "Do not touch" emitter
does, and the lead then drops with its note. Test:
`a_picked_start_with_keep_down_drops_the_lead_and_is_not_refused`.
