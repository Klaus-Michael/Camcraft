## #8419 - A crossing microlift return falls back to a full retract

**What was decided.**

- `machining2d::microlift::link_at_retract`: when a LOW (non-high)
  return's profile fails the posting crossing check (`try_prof`), the
  operation is no longer refused with `MICROLIFT_REFUSAL`. That one
  return posts the full-retract shape instead - lift to the retract
  plane, rapid across to the lead, and back down as the plain join
  descends onto the next pass's start - the same shape the planner's
  plain join (the 3-D ladder's `None` join in `machining3d::hsm`) and
  the proved high return post. The descent is the plain join's own
  dive: the 2-D `descent_dive::feed_down` at `plunge_feed`, the 3-D
  `descent::feed_down` at `plunge_feed` with the level's guards -
  never the cutting feed (the review of #8527).
- This reverses #2237's point 5 ("Refuse a crossing low microlift
  without a rapid landing proof") and its dropped option "Promoting a
  crossing low return or substituting an axial entry: rejected because
  a legal low return proves neither the whole rapid landing disc nor a
  plunge column clear" (#2237's record file
  `docs/decisions/2237-pocket3d-mask-crossing.md` was gathered into
  `RECOMMENDED.md` at the 0.23.0 cut). What now proves the plunge
  column, in place of the rejection: the landing is tested at post
  time - the full tool disc at the lead, down to the plane, against
  the moves already posted (`plunge_law::disc_into_solid` with the
  caller's material top and tool radius, the 3-D ladder adding its
  rest-mask top) - and the dive runs through the plunge law's own
  guards. A legal low return proves nothing; the posted moves do.
- The retract plane (`hop_z`, the caller's retract-or-clearance plane:
  `machining3d::ladder` derives it as `retract_z.unwrap_or(clearance_z)`
  capped at `clearance_z`) carries the traverse. A low return's own
  scaled lift is no proved landing plane and never rides the traverse.
- The landing is tested, not the crossing: where the law cannot prove
  the landing, the named refusal stays and nothing posts - an unproved
  post is never emitted. (The first head of this branch probed the
  fallback shape under `arc_cross::moves_cross_prior` instead; that
  probe could never fire - it reads only Feed moves, and the fallback's
  vertical leg has no XY length - so the refusal was dead code. The
  review of #8527 replaced it with the landing test above, and the
  pin below goes red when the check is removed.)
- Pins updated to the new behaviour: microlift Case 3
  (`microlift_tests.rs`) pins both faces - the issue's fixture refuses
  with nothing posted (the disc at the lead is unproved), and the same
  fixture with a cut that clears the disc posts the fallback at the
  plunge feed; the lift_swept crossing test (renamed
  `a_crossing_low_return_falls_back_to_a_full_retract`) pins the
  fallback's shape. The proved-high return stays allowed exactly as
  before (`a_rapid_landing_on_a_sub_cell_wall_strip_is_refused` keeps
  its shape: the high branch is untouched).

**Why.**

- Issue #8419: a 3D Pocket Adaptive with helix entry over a single
  rectangular island was refused - "entry refused: a crossing
  microlift has no proved rapid landing" after a partial path of 2579
  moves. The issue's expected result: "the generator falls back to a
  full retract for that one return instead of refusing the operation."
- The refusal was extra strictness over a convention the generator
  already runs: the joins the planner does not make microlift post the
  same full-retract shape on the same plane (the `None` join arm), and
  the level-to-level traverses ride the clearance plane. The
  planner's microlift choice is a speed choice, not a safety law; a
  return whose low profile cannot post now degrades to the plain
  join's shape instead of costing the operation.
- The red pin (`crates/app/tests/pocket3d_helix_island.rs`, from the
  issue's own reproduction: the same fixture, parameters and tool)
  failed at the baseline exactly at the reported refusal, with the
  same 2579-move partial path. The issue's job still posts after the
  fix: its landing sits on cleared stock, the disc test proves it,
  and the dive runs at the plunge feed.

**What was considered and dropped.**

- An unconditional fallback with no landing test: dropped - it could
  post a traverse and dive into a column no earlier move cleared
  (#2237's point 5, still right about that). The landing test keeps
  the "never emit an unproved post" promise (Prime Directive); the
  named refusal stays as the last resort, and now it can fire.
- Probing the fallback shape under the crossing law
  (`arc_cross::moves_cross_prior`): dropped in the review of #8527 -
  the probe read only Feed moves, the fallback's legs are vertical,
  and it passed by its own shape, so the refusal it guarded was dead
  code. The landing test replaced it.
- Riding the traverse on the low return's own scaled lift (the old
  comment's "axial fallback"): dropped - that plane is no proved
  landing plane; the lift_swept wall-strip fixture shows a low rapid
  landing over uncleared strip stock.
- Promoting the return to `high` at post time: dropped - the
  `LinkLaw::high` proof lives in the planner; flipping the flag in the
  microlift module would bypass it. The high branch keeps its
  proven shape untouched.
- Probing the high branch's landing too: not done - its shape is
  planner-proved, and a new test there could refuse cases that are
  green today. The high branch and the tiny-gap branch do share the
  corrected descent (the plain join's dive at the plunge feed).

**What it would cost to change later.**

- If a caller's retract plane can sit below part material (a
  user-set `retract_z` under an island top), the fallback traverse
  rides it - the same exposure every plain join and level traverse
  already carries. A future law could clamp the fallback traverse to
  a clearance-derived plane; the pins and this file would change with
  it. `MICROLIFT_REFUSAL` stays live for a fallback whose landing is
  unproved, so the refusal text and its `approach::refusal` entry need
  no change.