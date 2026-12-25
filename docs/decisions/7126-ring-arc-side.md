## #7126 - 2D Pocket ring arcs stay on the cutter-centre side

**Decided:** fix the path, not the check. The Offset rings and Waterline
rings of a 2D Pocket (`pocket_emit`, and `pocket_avoid` with keep-outs)
fit their arcs on the cutter-centre area's side only (`ring_fit`, the
sided fit of #1579), as the 3-D levels already do (#5440). `ring_fit`
fits the pass two-sided as before, then reads the side on each arc's own
run of vertices; a run that has the area on one side only is fitted again
sided, and an inner run (area on both sides) keeps its arc. The
verifier's gouge law and its allowance do not change, and the `Gouge`
finding keeps its form.

A first version read the side once for each pass. The quick gate held
it: `fig8_outside_adaptive_starts_in_air_and_ends_on_the_part_wall` got a
gouge, because one pass can run along the stock edge with the area on one
side and then along the part with the area on the other. The side for
each run removes that, and that test is green again.

**Why:** a repro on main (a 3.3 x 2.1 mm "D" counter and a 3.0 x 2.4 mm
ellipse, a 1.5875 mm end mill, stock to leave 0) put the arc-fitted finish
ring 0.004 mm inside one tool radius of the wall: the two-sided fit lets an
arc pass a vertex by up to half the 0.01 mm fit tolerance toward the wall.
Zigzag, which posts no arcs, sat at 0. With a model chord excess of
0.0075 mm (a meshed letter wall) the law keeps only 0.0025 mm, so verify
held one move per level, and 0.00254 mm of stock to leave cleared it, as
the issue reports. So the finding was true (a 4 um overcut), and the path
was the thing to correct. With the sided fit verify is silent (pinned by
`ring_arcs_in_a_small_curved_pocket_touch_the_wall_without_a_finding`).

Two numbers, apart (#7597). The slack: the sided fit lets a vertex stand
up to `ARC_SIDE_SLACK` on the part side of an arc, 1e-3 mm (1 um). The
readings, in mm inside one tool radius, on main at `26a7f36a9`: the "D"
counter about 0.00004 (4.1e-5 climb, 4.0e-5 conventional); the ellipse
0.00001 climb and 0.0006 conventional; the ellipse with an island 0.0013
(climb and conventional), under that case's own 0.0015 mm bound. With
`ring_fit` changed to keep the two-sided `fit_arcs` on every run (a probe,
not committed), the same rings read 0.0040 (counter), 0.0044 (ellipse)
and 0.0053 (island), both climbs.

**Dropped:** a depth on the `Gouge` finding (the issue's other option). It
changes a public warning type that many matches use, and it would only
explain a finding that the path no longer makes. It can be its own issue.
Also dropped: a looser gouge allowance for rings, which would forgive real
overcuts.

**Cost to change later:** small. `ring_fit` is one function in
`machining2d::arc_side`; going back to the two-sided fit is a one-line
change at each of its three call sites.
