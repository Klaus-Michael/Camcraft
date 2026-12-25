## #8063 - a 3D Finish says when its include boundary limits nothing

**Decided.** A 3D Finish still accepts an include boundary that limits nothing. The
operation now has a note that says so. The note names the two controls that do limit a
3D Finish: picked faces and an exclude boundary. The answers of `set_operation_area` and
`get_operation_geometry` have the same sentence when the includes are the only area
controls. No move of a path changes.

**Why.** This is option (c) of the three options in #8103. That pull request made the
path equal to the path without the include, and it left this question open. An include
is a union, so it can never limit a finish that already covers its whole model. A user
who draws a boundary round one part of a relief must see that the whole model is cut.

**Dropped.**
- **Refuse it by name at the generation**, as #5640 does for the clearing kinds. The
  record of #5640 leaves the finish family out of that refusal, and
  `flipped_finish3d_picked_source_and_boundary_match_baked_geometry` requires such a job
  to generate and post. A refusal would stop saved jobs whose path is correct.
- **Keep it silent.** `area_applies: true` alone reads as a limit.
- **Compute the area in `set_operation_area`.** That door does not resolve the area. So
  it says the sentence only where no computation is necessary: a 3D Finish with includes
  and no other area control.

**Two cases from the review.**
- The note does not say that the path stays the same. Beside a "Do not touch" item it does
  not: the include widens the area that the item is taken from. The include still limits
  nothing there.
- The two answers do not have the sentence for a flat or bull-nose end mill. `generate`
  refuses such a 3D Finish inside area controls, so there the include has an effect.

**Limits.** A path that was generated before this change has no note until it is
generated again. It does not read Stale, because its moves are the same.

**Cost to change.** To refuse instead, change one condition in `apply_includes`
(`boundary_include.rs`) and the expectation of the test above.
