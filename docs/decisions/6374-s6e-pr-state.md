# #6374, replace slices a to d as one PR (state of 20 Dec)

Decisions taken while the four shelf slices were brought up to `main`
(items 1 to 8 on 18 Dec, items 9 to 11 on 20 Dec).

1. **One PR for the four slices.** The code change is about 1600 lines
   (tests, data, docs and decision files apart). Chosen: one PR, because the
   slices are stacked and each one needs the one before it (callout record,
   operations, MCP, true bore); a split would need three branches that all
   gate on the same fixture. Dropped: a split after slice c.
2. **The #7462 fix is main's.** Slice a carried the same fix as #7514. The
   copy is dropped; `model.rs` and `model/geometry.rs` equal `main`.
3. **The solid-law grant is main's.** #7488 (the same grant, "on a cutting arc
   only") is on `main`. `solid.rs` and `solid_index.rs` equal `main`; slice d
   keeps only the stated bore (`ThreadBore::wall`). Dropped: slice d's copy of
   the grant and its stamp word.
4. **The mouth proof is #7306, and it is on `main`.** The test
   `the_thread_mills_of_both_replaced_holes_post` runs: a thread mill with
   the run of one pitch past the exit face posts on the two replaced holes of
   the plate. The law of #7306 reads the rim on `ThreadBore::wall_circle`, and
   that circle is the stated bore of a callout.
5. **Reason after a repair: "import the file again".** `detect_threads`
   refuses on repaired facets, so the older words "run detect_threads, and if
   it refuses, import the file again" sent the user to a step that cannot work.
   Pinned by `after_repair_model_the_step_named_is_the_import_and_it_works`.
6. **Tool text.** `generate` and `verify` say "an axial hole": the notes match
   axial holes only.
7. **Boundary ratchet.** The new modules named `flecs_ecs` four times
   (`flecs_ecs_lines` 105 -> 108 with the lines of #7238 on `main`'s count).
   The three later modules of the feature take `Entity` and `World` from
   `thread_callouts`, which names the crate once. The count is 105, as the
   baseline. Dropped: raising `xtask/boundary-baseline.txt` (a process file).
8. **The project step is v109.** `main` took v103 for the maximum chip load of
   a tool (#6137), v104 for the contour tab positions (#7882) and v108 for the
   deep-hole pecking group (#4095). Other pull requests named v105, v106 and
   v107. The step of the replaced threads is v109, said on #681 before use,
   and stands above all of them. A file with several keys takes the highest
   step, and this build reads all keys. Whoever merges second renumbers.
   Dropped: v106, because a step below v108 would not stand above every
   other step.
   Pinned by `the_project_file_keeps_the_bore_and_the_way_back` and
   `a_file_with_both_steps_takes_the_higher_one_and_reads_both_keys`.
9. **A stated bore is read before a wire thread insert.** `main` took the wire
   thread insert of a Thread operation (the hole drawn at the nominal size of
   the insert) while this branch waited. One `ThreadBore` can now state a bore
   (`wall`, from a callout) and an insert (`insert`, from the operation). The
   solid law reads the stated bore first and tries no other circle; the crest
   region reads a rim on the stated bore first. Each bore of `main` (no
   callout) reads as on `main`. Why: the facets of a replaced thread are the
   bore that this feature made, so a second circle can only excuse a wall that
   is not there. Dropped: the insert first (it excuses up to 0.01 mm more of a
   rim that stands inside the stated bore). Pins:
   `a_stated_bore_is_read_before_the_nominal_of_a_wire_insert`,
   `a_rim_on_a_stated_bore_is_read_before_the_nominal_of_a_wire_insert`.
10. **The recognition band of a stated bore is main's.** `main` now reads a
   wall on a circle with the band of that circle (2 % of its radius, at least
   0.1 mm). The stated bore takes that rule. Before, its band was 2 % of the
   minor radius: for a bore above 5 mm radius the band is now wider by 2 % of
   the distance from the minor circle to the bore (0.003 mm for 9/16-12 UNC).
   The band only recognises a wall. Each vertex stays within 0.01 mm of the
   stated bore, and the cut stays held to the declared major circle. Pins:
   `a_bore_that_is_not_the_stated_one_is_refused`,
   `the_cut_is_held_to_the_declared_major_circle_not_to_the_bore_and_the_depth`.
11. **A wire insert of the thread of the callout is refused by name.** A hole
   on a callout keeps the basic minor radius of its thread. The door of the
   insert needs the minor radius of the insert's own tapped hole. For an
   insert of the thread that the callout names, that radius is larger than
   the major radius of the thread, so the door refuses the declaration
   ("needs its STI minor between ..."), and the operation stays as it was.
   Pin: `a_wire_insert_on_a_replaced_thread_is_refused_by_name`. An insert of
   a smaller size passes the door when its band holds that minor radius
   (6.5 x 1.25 on M8x1.25). The stated bore is then read first (item 9): the
   posted program is the same with and without the insert. Pin:
   `a_wire_insert_that_passes_its_door_changes_no_program_on_a_replaced_thread`.
   A callout that names an insert is not part of this change.
