## #8915 - A change of the commands or of the post gate runs the whole app suite and the UI lib tests

**What was decided:** a diff with a file below `crates/app/src/commands/`, or with a file `posting*` or `post_*` in `crates/app/src/`, selects each suite of `camcraft-app`, its lib tests and the whole step `ui suites: lib` in the quick plan. The rule is in `xtask/src/quick_app_rules.rs`.

**Why:** the maintainer took way 1 of the issue (the `Maintainer:` line on #8915, 2026-12-25), about 18 minutes for each such pull request. #8726 changed a rule of the commands. Its quick plan had 23 steps and was green, and 13 tests were red on `main` after the merge (#8897). A Gate map names what a suite is about. It does not name each rule that the documents of the suite pass.

**Choices inside that:**
- The files `post_*.rs` (for example `post_run.rs`, which chooses the writer of a post) are in it. Way 1 of the issue names only `posting*`, and the `Maintainer:` line says "posting code".
- A deleted file counts too: a rule that is gone is a changed rule.
- A suite in `SLOW_BINARIES` (one in app, about 40 s) is in it, because the decision says the complete tests. A diff that falls back to batch (geometry, cl, a `Cargo.*` file) gets the steps of batch, as before.
- A changed `#[ignore]` test of a suite that runs whole keeps its own step with `--heavy`, and its "skipped" line without it. The whole-suite step does not run ignored tests. Before, such a test had no step and no line in each whole suite.
- `camcraft-ui` also gets its lint step, as each crate with a step does.
- The named UI readers of #8427 stay for each other file of `crates/app/src/` and for the post scripts. Where the whole UI lib runs, they do not run a second time.

**Considered and dropped:**
- More module names in the Gate maps of the 13 tests. It finds these 13, and the next rule has other readers.
- An input of `pr-test.yml` for a `P1` (way 2 of the issue). The merger must then remember it, and the author does not see the red test before the review.

**Not changed:** a rule in another folder of `crates/app/src/` (for example `plate/` or `operation/`) still selects by Gate maps.

**Cost to change later:** one line in `RULES` for each path.
