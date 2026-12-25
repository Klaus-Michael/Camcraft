## #6374 - A modeled thread becomes a tap-drill bore (slice S6a)

**Decided.** `EditThreadCallouts` replaces modeled threads of a STEP model with
bores at the tap-drill size, and puts them back. Each call is all or nothing
and one undo step. No tool and no button reaches the command in this slice.

1. **One rule gives the geometry.** The facets are
   `plug(original, all callouts)`. The original is the model before its first
   replacement: the facets, the solids, the B-rep face table and the thread
   record. A replace and a restore both start from it. With no callout left the
   facets are the original, bit for bit. Pins:
   `a_restore_builds_from_the_original_whatever_the_order`,
   `each_solid_of_a_model_keeps_its_own_facets`.
2. **Only a certain thread is replaced.** The state must be `ready`. A thread
   that is partial, blind, cut by another feature, left-hand, or of no certain
   size is refused by name, and the other threads of the call stay too. The
   plug then checks its result (closed, radius, volume, locality), so a find
   that does not fit its facets is also refused. Pins: the three
   `..._refused...` tests.
3. **The record holds the widths of the root flat and the crest flat.** The plug
   needs them for its volume check. A record of an earlier build has none: the
   refusal says "run detect_threads".
4. **The B-rep face table is dropped while a bore stands.** Its faces describe
   the modeled thread. The hole centres then come from the mesh, as for a model
   with no table. A restore brings the table back.
5. **The project file keeps the original, at version 109.** An older build would
   keep the bore and lose the thread without a word, so it must refuse the file.
   A callout that does not read refuses the file. The file holds the facets of
   the model two times while a thread is replaced.
6. **A callout that does not match the facets holds the post.** The load builds
   the geometry again and compares it within 1e-6 mm. If it differs, the load
   says so, the callout is not used, and the post is held by name. The way out
   is to restore all threads (this gives the original model) or to import the
   file again. Pin:
   `callouts_that_do_not_match_the_facets_hold_the_post_until_a_restore`.
7. **A callout of a file is proved by the original.** The bore does not say
   which thread it is for: the 6.8 mm of an M8x1.25 fits the left-hand thread
   too. The load makes each callout again from the original thread. The hand, the
   major diameter, the pitch and the tap drill must agree. If one differs, the
   callout is treated as in point 6: the project opens, the post is held, and the
   restore gives the modeled thread. Nothing is repaired without a word. Pin:
   `a_callout_that_the_original_thread_does_not_prove_holds_the_post`.
8. **A part with a replaced thread is no fixture.** Collisions with a fixture are
   checked against its mesh, and the bore is wider than the crests of the real
   thread. `add_fixture` refuses such a part until its threads are restored, and
   a file with that state is refused. The other way, a collision check on the
   original geometry, needs a second mesh in each check. Pin:
   `a_part_with_a_replaced_thread_is_no_fixture`.
9. **A bore crosses nothing.** A feature between the two end faces, such as a
   small hole that stops inside a crest, is in no end loop. Each new facet is
   compared with each other facet of the model, also of other solids, through one
   hierarchy over the new facets. An intersection refuses the thread by name.
   Contact (0.000001 mm) is no intersection: a plate can stand on the part. Pins:
   `thread_plug/crossing.rs`, `a_bore_does_not_go_through_another_solid`.
10. **Each landing of facets drops the geometry signature.** The signature was
   kept by the revision number. Undo puts the number back, and the next edit used
   it again for other facets, so a path of the undone edit read as current. This
   is a correction for each model edit, not for replaced threads only. Pins:
   `an_edit_after_an_undo_never_reads_the_digest_of_the_undone_edit`,
   `a_new_replacement_after_an_undo_has_its_own_signature`.
11. **What other commands do.** A repair and a new scan are refused while a
   thread is replaced. An update from a file drops the callouts and says how
   many. A copy, a delete and its undo carry them. A stock made from the model
   gets the bore. A raw-stock-only mark is dropped, as in each change of the
   model's geometry; undo brings it back.

**Why.** Two threads can share an end face, so a bore that is cut into facets
that hold a bore already could not be taken out again. One original and one pure
function have no such case.

**Dropped.**
- A command that removes callouts and keeps the bore. The restore of all threads
  is a way out that loses nothing.
- File keys for "set by user" and "forced". No command of this slice can set
  them. The slice that adds one takes its own version step.
- The original as an index map over the new facets. It is smaller, but a fault in
  it would lose the model.

**Cost to change.** The file key needs a version step. The rest is two small
files and the record component.

## #6374 - the fixture library takes no part with a replaced thread

**Decided.** `entry_from_model` refuses a model with replaced threads, by name.
The save dialog keeps the name of a fixture, so a thread that is replaced after
the dialog opened (the fixture untagged first) reached the library.

**Why.** The library keeps the shape of a file. A fixture that comes back from it
holds the wider bore, and a tool that clears that bore can touch the crests of
the original. The check is made where the entry is made, so each caller has it.

**Dropped.** A check in the dialog only. It cannot see a change that is made
while it is open.

**Known limit.** A closed void that lies inside one wall facet of the new bore
is not seen by the crossing check of the plug: every edge of that void ends on
the facet plane or stays on one side. A void of that kind in the original model
is not a case of an ordinary STEP part, and the volume and closure checks of the
plug stay.
