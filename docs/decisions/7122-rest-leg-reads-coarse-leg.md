## #7122 - The rest leg's restarts and links read the coarse leg

**Decided.** The rest leg of a 3D Pocket with `rest_rough` gets the moves
of its coarse leg. A pass restart (`reentry::reenter`) refuses a helix or
a ramp that crosses one of them at one depth, and takes the next candidate:
the ramp along the pass, then the named plunge. A keep-down link that
crosses one of them lifts to the hop. The question is the generators' pair
law (`verify::crossed_pairs`) read on the two legs joined
(`machining3d/coarse_cross.rs`), at `ARC_FIT_TOL`. The verifier reports by
`verify_crossed_pairs`, which also takes two joints a hair apart as a touch
(#7035). Thus the planner is a little the stricter, and an entry that the
verifier accepts can change too.

**The stamp.** The path of a saved 3D Pocket with `rest_rough` can move on
unchanged inputs. A scoped salt (`operation/stamp_7122.rs`) makes each such
cache read Stale once, and the post refuses it until it is generated again.
The salt is on the whole kind with `rest_rough`, because the parameters do
not show whether a path crossed. A 3D Pocket without `rest_rough` and each
other kind keep their stamp.

**Why.** The two legs are planned on two builders and joined after. The
restart proof read the rest leg's own moves only, and the verifier reads
the joined path. On a 30 mm cube with a step (12.7 mm offset-rings rough,
then a 6.35 mm offset-rings rest op at stepdown 1.5) a restart ramp of the
rest leg crossed a ramp of the coarse leg at one depth. The post was held
for 2 crossings, with a helix entry and with a ramp entry. It is now held
for none.

**Dropped.**
- The band test alone (`moves_cross_prior`), as the restart uses for its
  own leg. It refuses a ramp that only passes over an earlier one, so
  entries that post today would turn into plunges. It stays as the cheap
  first step, and the exact law decides.
- To keep the coarse leg out of the shared ladder, as #8220 decided. Its
  two reasons were that the ladder is shared and that the verdict on other
  paths would stay wrong. #8220 corrected the verdict. What the exact law
  still finds is a true crossing, so the planner must avoid it. The plain
  ladder and the coarse leg pass no coarse moves and do not change.
- To plan the two legs on one builder. Each proof of the ladder (cleared
  column, stay-down, notes) would then read the coarse leg too, and paths
  without a crossing would change.

**Not covered.** The restart of a tool that is not centre-cutting, over a
solid core, takes its fallback without this check, and a shell leg's own
feeds (`feed_leg`) are not checked against the coarse leg. The verifier
still holds the post if one of them crosses. The link check is pinned on the
ladder itself, with a made-up coarse cut across a real keep-down link. No
whole operation is known that has such a link.

**Cost of the check.** After the band test, each question reads the whole
coarse leg. It is asked of a pass restart and of a keep-down link, not of
each move. A coarse leg of tens of thousands of moves with many restarts
would make it slow; no gate suite shows that today.

**Cost to change later.** Low: one file and two call sites.
