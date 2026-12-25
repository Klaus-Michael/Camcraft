## #8427 - The quick gate runs the named UI tests that read app and the posts

**What was decided:** the quick plan gets one step, `ui lib (named readers)`, for a change in `crates/app/src/` or of a built-in post. It runs a fixed list of UI lib test modules (`xtask/src/ui_readers.rs`), one list for each of the two areas. A change below `crates/app/tests/` gets the step `xtask gate map pin`, which runs one test, `gate_maps_tests::no_gate_map_names_a_moved_module_as_app`.

**Why:** the maintainer took the named tests, not the full `ui suites: lib` step of 7 to 15 minutes (the `Maintainer:` line on #8427, 2026-12-24). #8233 changed only `crates/app` and made `main` red (#8422, `v2_mark`). #6435 added a post, and two `post_pick` tests would have failed. #8455 added an app test file without a Gate map, and only the joint test of the merge round found it.

**Choices inside that:**
- Each file of `crates/app/src/` selects the app list, not only the stamp and the status files. A list of app files would miss the next file that the status reads.
- The list is by hand. A test resolves each module in the UI source tree, because a libtest filter that matches nothing passes with 0 tests.
- `crates/app/src/posting*` also selects the post list: `posting.rs` holds `BUILTINS`.
- Only the one Gate map test runs, not its module. The other tests of the module plan real diffs, and they take minutes in debug. Batch keeps them.
- The step does not add `camcraft-ui` to the lint step. The diff does not touch that crate.

**Considered and dropped:**
- To select the UI modules by the app modules that they import. Almost each UI test imports `camcraft_app`, so the step would be near the full suite.
- The icon pin of #7406 (`assets/ui/`). It is a different input, and #7406 stays open for it.

**Not changed:** a UI test that is not in the list and reads app is still found by batch only. Its module is then added to the list.

**Cost to change later:** one line in `AREAS` for each module.
