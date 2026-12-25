## #7557 - 3D selection takes SolidCraft's sel_face and sel_edge

**Decided.** A selected model, fixture or stock in the 3D view is drawn with
the theme tokens `sel_face` (face fill, wireframe) and `sel_edge` (edges,
stock fill) of SolidCraft's table, read each frame through
`colorvision::selection_inks`. The shader no longer holds an amber literal
(`fs_main` takes `u.hot`). The palette tables `select_hot` / `select_warm`
read the built-in tokens (const), and `palette_live` puts the live tokens of
a theme file on top, so a theme switch needs no restart.

**Why.** One theme, one look in both apps. The old amber was also the "rest"
verdict colour (0.98, 0.72, 0.20), so a selected part looked like material
left behind.

**Contrast (CIEDE2000, normal eye; the same pairs under protan, deutan and
tritan are in the PR body).** Face/edge against rest 56/63, gouge 46/49,
feed 56/61, plunge 44/47. Both blues stay 20 or more from rest and gouge in
every mode and on both grounds (pinned by test).

**Two collisions that the tokens bring, and what was done.**
1. The plain stock tint (steel blue) is close to the selection blue (face
   8.3, edge 12.3). The gate pair "selected/plain stock" now compares the
   stock as drawn (tint, alpha, ground): selected stock wears `sel_edge` at
   alpha 0.70 (was 0.55), 21.6 apart from plain stock in the normal eye,
   22 to 25 in the three modes, on the dark and the light ground.
   Dropped: `sel_face` at 0.55 (13), a lifted `sel_face` (fails on the light
   ground, 4 to 7), and a new stock tint (would move unjudged/clean).
2. The wireframe line ink was 19.5 apart from `sel_face`, under the floor in
   protan. `edge_wire` on the dark ground went from (0.62, 0.66, 0.72) to
   (0.72, 0.76, 0.82): 25 apart.

**Rapid ink (3).** The old rapid blues were 1.7 to 16 apart from the
selection blues, so a rapid line over a selected face was hard to see. The
rapid ink is now near-white (0.95, 0.95, 0.95) on the dark ground in every
mode, near-black (0.05, 0.05, 0.12) on the light ground, and a dark gray
(0.35, 0.36, 0.38) on the light ground for protan and deutan (the plunge
ink there is near-black). Result: 23 to 48 apart from `sel_face` and
`sel_edge` in all four modes on both grounds, and 20.8 or more from feed,
plunge, rest, gouge and the pick violet (pinned by test). Dropped: a rapid
halo in the wide-line shader (a new pipeline for one colour), and another
hue (violet is the pick, orange is the cut and rest, red is plunge and
gouge). A rapid is now the one move without a hue.

**Rapids of the other operations (4).** A faded white is the grey of the part:
at the usual fade it was 14 units from it, and at 0.9 of the white it was 5 from
the rapid of the selected operation. So on the dark ground the rapids of an
operation that is not selected keep the faded blue that they had. On the light
ground they are the near-black, faded less than the other lines (0.7, not 0.6);
for protan and deutan a faded blue, because the selected rapid is grey there.
They are 20 or more from a plain part and from the selected rapid in all four
modes on both grounds (pinned by test). Limit: on a selected part the faded blue
is 14 from the face on the dark ground. Dropped: one fade for all rapids (no
value meets both floors).

**Not changed.** The Geometry page's picks keep their violet: they mark
geometry that an operation uses, not a selected model, and they have their
own table (`LineInks::pick`). The hover inks (gold) stay different from the
selection blue.

**Cost to change later.** Every colour is a token: a different selection
colour is a theme change, not a code change.

**Changed by #8695.** The faded rapids of the other operations are no longer the faded blue (dark
ground) or the blue / near-black (light ground); see `docs/decisions/8695-ink-pairs.md`. Every
rapid line is dashed, and the colour-vision sets moved their open boundary, include boundary and
arrow. The selection and the rapid inks above stand.
