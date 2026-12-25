## #8454 - The stamp module list, one module per line

**What was decided.** The 21 numbered `mod stamp_<issue>;` declarations move
out of `crates/app/src/operation/mod.rs` into a new
`crates/app/src/operation/stamp_modules.rs`, one per line, sorted by issue
number. `mod.rs` brings them back with `mod stamp_modules;` and one glob, so
every `super::stamp_<n>::` path stays. The write calls that shared a line in
`stamp.rs` get one line each, in the present order: the order feeds the stamp
hash. The six test modules at the end of `stamp.rs` move to
`stamp_test_modules.rs`; `face_feed_tests` stays, because `stamp_full` calls
it. The shared `#[path] mod` lines of `crates/app/tests/operations.rs` get one
module per line.

**Why.** Ten open PRs conflicted in one shared `mod stamp` line (the
measurement in #8454: 10 of 36 conflicted PRs, many in
`crates/app/src/operation/mod.rs`). One module per line, sorted by number,
puts two new fixes on different lines. Formatting only: no behaviour change,
and the split script asserts that the order of the write calls stays.

**The one code change the move needs.** Each moved `stamp_<n>.rs` keeps its
`write` function visible to the whole `operation` tree: `pub(super) fn write`
became `pub(in crate::operation) fn write` in the 21 moved files. The reason:
`pub(super)` names the parent of the module, and the move changed the parent
from `operation` to `stamp_modules`; `pub(in crate::operation)` is exactly the
scope the function had before the move (the first quick gate proved it: 21
`E0603 function write is private` errors at the call sites in `stamp.rs`, and
no other error). No call site, no signature and no body changed. The 10
untouched `stamp_*.rs` files (declared in `mod.rs` or in `stamp.rs` itself)
keep `pub(super)`; their parents did not move.

**What was considered and dropped.**

- Teaching the split script (`split8454.py`, from worker-1) to accept a
  commented module line: dropped. The script refuses a commented line by
  design ("look at it"). The one comment on `mod stamp_8398;` in `mod.rs`
  repeated the comment of its write-call line in `stamp.rs`, so the copy in
  `mod.rs` was removed and nothing is lost.
- Sorting the write calls in `stamp.rs` by number too: dropped. The order of
  the calls feeds the stamp hash; a new order would move every saved stamp
  and read every saved cache stale.

**What it would cost to change later.** Low. The two list files are plain
module lists. A new fix adds one line to `stamp_modules.rs` and one call line
to `stamp.rs`.

**The stack merge on #8384 (CHANGE 156616).** This branch now merges the head
of #8384 (`8151afdeb375b51e4a3998e9ba3a1d65a9247c8e`, merge commit
`53ecb227e8`), and it comes before the other P1 branches that collide on the
stamp line; each of them then needs only one merge. The #8384 branch left main
81 commits behind this branch's base, so its endpoint diff shows deletions of
files added to main after its branch point (`stamp_8135.rs`, `stamp_8369.rs`,
`stamp_8398.rs`, decision files, the `undercut_stepover` test). Those
deletions are merge artifacts, and the resolution rejects them: only the true
diff of #8384 (`git diff <branch point> 8151afde`, 15 files, +1026/−25) is
applied. In practice: one new call line in `stamp.rs` (8368, after the
traverse call, in the split's one-call-per-line format), one new entry in
`stamp_modules.rs` (22 modules now), and `pub(in crate::operation) fn write`
in `stamp_8368.rs` - the same visibility fix the split applies to the 21
moved modules. The verification: the merge delta against this branch's head
equals #8384's true diff, with the `mod.rs` declaration swapped for the
`stamp_modules.rs` entry.

The final run of the script could not happen: `split8454.py` cannot run on
either tree (on the split tree its module pass collects zero names and its
`assert names` fails; on #8384's tree its guard refuses the commented line
`mod stamp_air_stock; mod stamp_8368; // #8368: ...`). The manual steps above
are the exact equivalents: the declaration entry and the call line at #8384's
position, plus the visibility fix. The order of the write calls is unchanged,
so the stamp hash does not move.