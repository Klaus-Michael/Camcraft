## #8181 - A change of DEBUGGING V2 PATHS leaves no path of the other planner current

Reproduced on main `26a7f36a9` by the new pins: a 2D Contour generated
under v1 read Ok after the choice went to V2, and the reverse; a saved v1
Contour opened under V2 read Ok.

**Decided.**

1. **The planner is a term of the operation stamp** (`stamp_full`): when
   the V2 planner plans the kind on the planner of the world (the engine of
   the choice and of `CAMCRAFT_PLANNER`), the stamp digests one more salt.
   The stamp is read live, as for the stock or the setup, so a change of
   the choice makes the path Stale at once, and a project that opens under
   the other choice reads Stale too. No dirty flag and no setter hook.
2. **The v1 stamp does not change.** The salt is written under V2 only, so
   each saved project and each v1 path keeps its stamp and stays current
   under the default.
3. **Only the kinds that V2 plans** (`V2_PLANNED` in `planner_choice.rs`,
   today 2D Contour). The issue names the phase-1 kinds; but V2 refuses
   each other phase-1 kind by name, so it can never replace their v1 path.
   A Stale mark on them would block the simulation and the post of a mixed
   document (a v1 Pocket roughing before a V2 Contour, as the planner
   comparison pins use) with no way to make the path current again. Their
   v1 path is the path that each generation gives them under V2 too
   (`check` refuses, so no other path exists).
4. **The list and the V2 arms agree by a test.** `V2Kind::has_arm` (an
   exhaustive match in `generate::v2`) drives the V2 dispatch, and the unit
   test `v2_planned_is_the_kinds_with_a_v2_arm` holds `V2_PLANNED` equal to
   it for each phase-1 kind. `PHASE1_KINDS` stays the one list of the
   operations on the switch (**Path kernel on main**); `V2_PLANNED` is the
   part of it that the kernel plans. The V2 Pocket (#7797) adds
   `OpType::Pocket` to both.

**Dropped.** A planner field on the toolpath (a schema and project change
for a fact that the stamp already carries); a dirty mark from the Settings
setter (it would miss a project opened under the other choice and the
`CAMCRAFT_PLANNER` variable).

**Pins** (`crates/app/tests/view_prefs/planner_compare_stamp.rs`):
`a_contour_of_one_planner_reads_stale_under_the_other_and_generates_again`
(both directions; the new path is of the new choice, so a path generated
again under v1 carries no V2 note and is not held at the post),
`a_saved_v1_contour_stays_current_under_v1_and_reads_stale_under_v2`, and
`a_drill_stays_current_through_both_changes`. The first two were red on
main.

**With the post hold of main (#8193), after the merge.** A saved V2 path read under v1 is stale now, so the post refused it as "inputs moved since generation" before the V2 hold line could speak. The post now names a stale V2 path with its hold line ("the path is experimental ... turn DEBUGGING V2 PATHS off and generate again"); a current V2 path is held as before, and the walk that the simulation shares still reads a current V2 path. The CLI `process` generates what is stale: under v1 it generates the saved V2 path again and posts that v1 path, never the V2 one. The test of that route says so (`the_cli_generates_a_saved_v2_path_again_under_v1_and_posts_no_v2_path`); before the merge it expected a refusal. Dropped: refusing a stale V2 path in `process` instead of generating it again - the stale rule exists to make the user's path match the planner in force, and generating under v1 does that.
