## #4895 - Step c1: the offset rings guide with the load limit (stage 2)

**Decided.**

- Step c1 is row c1 of section 7.4 of `docs/design/path-kernel-k0-rev3.md`:
  "guide (2) or load (3): offset rings with the load limit and no
  full-width opening", law `rings_limit`. The stage function is
  `guide::rings_limit::rings_limit(region, opening, input)`. It returns
  `Verdict<LimitedRings>` or a named refusal of stage `Guide`. No other
  stage changes, no `Stage` value is added, nothing calls it (the c3 recipe
  will), and the kernel stays behind `CAMCRAFT_PLANNER=new`; no default
  changes, posting stays held, no a1 to a9 interface changes.
- **Guide, not load.** The design names the construction reading of "rings
  and rows" in the guide (5.2 item 1, 5.4 row "guide (2)": `LOAD_OVER`) and
  lists `RINGS_NO_OPENING` as a "Guide (strategy result)" (2.4 and the
  refusal table). The material reading is the load stage's, and it exists
  (a5, `load_limit`): the guide returns its rings as the cuts that a5
  reads (`LimitedRings::cuts`), and the law runs both readings. So c1 adds
  no load code.
- The rings are the loops of the tool-centre area eroded by `k x step`,
  `k = 0, 1, ...`, until it is empty. They are cut from the deepest outward
  (the design's "needs a cleared column or a helix opening"): each ring then
  takes new material on one side only, and no ring opens with a full-width
  slot.
- The opening is an input: the tool-centre circle of the helix about S
  (`Opening`). The helix and the flat circle clear the stock within its
  radius plus the tool radius. The entry stage proves that the helix fits;
  the guide checks only that the circle lies in the tool-centre area (grown
  by the tolerance): `OPENING_OUTSIDE`.
- The construction reading (5.2): each point of a ring is read against what
  is cut before it: the next deeper ring, or outside the opening circle,
  whichever is nearer. Above `step x (1 + PLAN_TOL)` (the limit of a5) is
  `LOAD_OVER` with its place. A ring with no point within the limit of
  anything cut before it, and any part of the deepest ring above the limit
  (it has only the opening to lean on), is `RINGS_NO_OPENING`, with the
  place and a fix that names the next strategy (zigzag rows).
- A ring wholly inside the opening circle cuts nothing and is not made; a
  note counts them.
- The reading is sampled one `h = step x PLAN_TOL / 2` apart, and `h / 2` is
  added to each reading (the distance is 1-Lipschitz), so the reading is
  high, never low, by at most `h / 2` (`LimitedRings::resolution`). The
  distance to the deeper rings is read on a uniform grid of cells of the
  limit. The work is bounded: 4 000 000 points and cells (`RINGS_TOO_LONG`)
  and 10 000 levels (`TOO_MANY_RINGS`, the old ring guide's name).
- The completeness guard of the other guides (0.1 mm2 of the tool-centre
  area that the tool discs along the rings and the cleared opening leave
  uncut: incomplete, with each gap named). The level sets always cover to
  within the polygon flattening, so it is a net; its incomplete path is
  tested on a set with its rings taken out.
- The old ring guide (`guide/rings.rs`, K2) is not changed. It stays the
  planner of the old kernel. Its clean-up rings and full-width marks have no
  place here: a clean-up ring is a ring with a partner farther than the step.

**Found while testing (not a bug of the stage).** The level sets of the wall
distance are not parallel curves where the area opens: an arm or a mouth
bulges the levels toward it, and the distance between two neighbour rings
rises above the step (a round pocket of radius 25 with an arm 14 wide:
2.06 mm at level 10, against the limit 1.68). The stage refuses it
(`LOAD_OVER` at the bulge). The same holds for a sharp convex corner of a
ring: it stands `step x sqrt 2` from the corner of the next ring.

**Why.**

- Decision 8 of #4895 and 5.1 to 5.4: the guide refuses a plan that breaks
  the limit; the rings never open with a full-width slot (2.2).
- Prime Directive: a ring that the stage cannot show within the limit is
  refused by name, never passed; a reading errs high.

**Dropped.**

- Putting the rings in the load stage: the load stage reads cuts and has no
  region of rings; the design puts the construction reading in the guide.
- Rings built outward from the opening (dilation of the opening): it would
  round every corner, but the last ring would not follow the wall. See the
  open question 1.
- An exemption of a sharp ring corner in a load place (Q16): 5.3 exempts
  only the material reading, so the construction reading has none.
- Clean-up rings and ring counts of the old guide.
- A `Stage` value for the rings: `Stage::Guide` is the stage.
- Ring order by the order stage (4): c1 gives the order deepest first, as
  the opening needs it; the order stage keeps its own law later.

**Open questions and new numbers (wait for the maintainer).** Each is a
reading that I took as the smaller, stricter one; none is a rule.

1. **Sharp corners and bulges.** The construction reading has no corner
   term, so a ring with a sharp convex corner (a square pocket) or a
   bulge (an arm, a mouth) is refused `LOAD_OVER`. The rings guide then
   serves round-ish pockets only. Options: (a) keep the refusal, so the
   planner falls to the zigzag rows (recommended for now: it is safe); (b)
   build the rings by dilation of the opening, with round corners; (c)
   exempt the corner places in the construction reading too. This needs 5.3
   to change, thus his word.
2. **The sampling `h = step x PLAN_TOL / 2`.** A new number (the a5 piece is
   `step x PLAN_TOL / 4`). It makes the reading high by at most 0.02 for
   step 1.6, under the tolerance 0.08.
3. **The work bounds** 4 000 000 points and cells (the bound of a5) and
   10 000 levels (the bound of the old guide): no number is new, they are
   reused.
4. **What "no legal opening" is.** I took: within the limit of the opening
   circle, outward only (a ring inside the circle reads 0). The design does
   not say whether the first ring may stand inside the cleared column or
   must touch the flat circle's disc; no minimum overlap is made up.
5. **The tool-centre area has the keep-out in it** (the other guides read
   `center()` only): not checked again here.
6. **The opening is an input of the guide**, built by the c3 recipe from the
   a1 seed and helix, as a8 builds the bored stock. The design (2.2 for the
   rings) lists no opening input; the name `Opening` is mine.

**Not covered.** A plan with several pieces of the area (each piece needs
its own opening and seed, 2.4): a piece with no opening reads
`RINGS_NO_OPENING`, and one piece is planned. A mouth, an arm and a sharp
corner are refused (above). The recipe, the order, link, entry and finish
for rings are c3; the app does not call the stage.

**Moved readings.** None: no caller. The old planner and the a1 to a9 laws
are unchanged.

**Cost to change later.** Low. One module (`guide/rings_limit.rs`, its
`reading.rs`) and its law (`tests/laws/rings_limit*.rs`); no caller yet.

**The tolerance (review of `a5c28b442e`).** The tolerance of the rings input is a fit tolerance, never cleared stock. It is refused by name above the plan tolerance (`PLAN_TOL`, 0.05 mm), because the coverage guard forgives it. A ring is left out as "inside the opening" only when the opening clears it within the kernel tolerance. Dropped: a tolerance tied to the step (a quarter of the step would still forgive 0.4 mm of stock at a step of 1.6). Law: `rings_limit_a_tolerance_never_counts_as_cleared_stock`.
