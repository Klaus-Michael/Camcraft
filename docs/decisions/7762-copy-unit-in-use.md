## #7762 - The target seed copies each unit hash on its own, keeps the units the target holds, and refuses a worktree that has built local crates

**Decided.**

- `copy_unit` in `xtask/src/seed.rs` now recognises a package directory (a
  `build/<package>/` entry of cargo's nested layout: a directory whose
  children are all unit-hash directories, `.seed-` debris ignored) and copies
  **each unit hash on its own**:
  - A hash the target does not hold is copied under a temporary name and
    renamed once: the unit is complete or absent, never half there.
  - A hash both sides hold is replaced by the source copy. The replacement
    keeps the times of the copied units consistent; the pin
    `a_seeded_checkout_finds_a_build_script_dependency_fresh` needs it: a
    skipped unit would leave the target's newer time over an older copied
    fingerprint, and cargo would compile the dependents again. The same hash
    does **not** mean the same content (the guard below): the replacement is
    safe only because a worktree that has built local crates is never seeded.
  - A hash only the target holds is **never touched**. Before this change,
    the per-package `remove` deleted the whole package tree of the target
    and destroyed the units this worktree built itself; the gate then failed
    with E0463 "can't find crate" on untouched crates when a shared local
    sccache was in use.
- An empty package directory copies nothing and touches nothing. Entries
  that are not package directories (the legacy single-unit entries of
  `deps/`, `.fingerprint/` and `build/<package>-<hash>/`) keep the former
  whole-entry copy. Children with a `.seed-` prefix are skipped (debris of
  an interrupted copy).
- The local-package filter (`is_local` in `copy_units`) is unchanged: a
  nested package directory is named by the bare package name, so the units
  of a local package are still never copied.
- A worktree that has already built a local crate other than `xtask` is
  **not seeded** (`has_built_local_crates` in `xtask/src/seed.rs`, checked
  in `seed` before the source loop). The note is "this worktree has built
  local crates; not seeded" and no marker is written, so a later gate tries
  again. The same unit hash does not mean the same content: a crate that
  includes a file from `OUT_DIR` names its worktree in the crate metadata,
  so two checkouts hold the same hash with different content. Replacing
  such a unit after the target's local crates were built against the
  target's copy leaves cargo's fingerprints `Fresh`, and the next crate
  above it fails with E0460 "found possibly newer version". `xtask` is
  exempt: the gate builds `xtask` before it seeds, so every worktree holds
  its units. The check reads `build/`, `deps/` and `.fingerprint/`, so both
  cargo layouts are covered.
- Pinned by `seed_tests::a_unit_hash_only_the_target_holds_is_kept`: the
  source holds hashes 00 and 11 of one package, the target holds its own 22
  and 00 with older content. After the seed, 22 keeps its own content, 11
  is copied in, and 00 takes the source copy.
- The guard is pinned by
  `seed_tests::the_seed_guard_exempts_xtask_and_refuses_a_built_local_crate`
  (synthetic: an `xtask`-only worktree is seeded and its `xtask` units stay
  untouched; a worktree with a unit of another local crate is refused,
  copies nothing and writes no marker) and by
  `seed_tests::a_worktree_that_built_local_crates_is_not_seeded` (the
  real-cargo probe of the review: two checkouts of a workspace with two
  local crates and a build-script dependency, each built on its own; after
  the refused seed the edited workspace still builds, where the replaced
  build-script unit fails it with E0460).

**Why.**

- The ORDER for #7762 and the maintainer line on the issue (2026-12-24):
  "`copy_unit` must not delete units that are in use". The units in use are
  the unit hashes only the target holds: they are the build products of this
  worktree, and cargo reads them in the next build. Deleting them forces a
  rebuild, and with a shared sccache the rebuild hits E0463 on untouched
  crates.
- The same-hash replacement stays because an existing pin requires it (see
  above): the seed source carries older mtimes, and a newer unit left in
  place would dirty the copied dependents.
- The BLOCKER of the counted review of this PR (2026-12-24) and its
  real-cargo probe: the seed replaced a build-script unit in a worktree
  whose local crates were built against their own copy; cargo called them
  `Fresh` and the next crate failed with E0460. The probe shows the fault
  on `main` and on the first head of this branch; the guard turns it green.

**Dropped.**

- Skip-if-exists for every unit (replace nothing): it breaks
  `a_seeded_checkout_finds_a_build_script_dependency_fresh` — the target's
  newer seedbase units would leave seeddep's older copied fingerprint dirty,
  and the build shows "Compiling seeddep" again, which is what the seed
  exists to prevent.
- Keep the per-package `remove` + rename and add a hash list afterwards:
  the remove is the bug; a tree that was not enumerated first cannot be
  removed safely.
- Rename over an existing hash directory: `rename` onto a non-empty
  directory fails. The tmp + remove + rename pattern of this file stays,
  scoped to one hash.
- Skip only the hashes that both sides hold, instead of refusing the seed
  in a worktree that has built local crates: the review found it not
  enough. Such a worktree gains little from a seed — its dependencies are
  built already — and the probe shows the E0460 fault comes from the seed
  replacing units in a worktree whose local crates were built against their
  own copies. The guard refuses the whole seed in that state.

**Cost to change later.** Low. The per-hash copy and the guard in
`xtask/src/seed.rs` and their pins in `seed_tests.rs`. If cargo changes the
nested layout again, the detection (a directory whose children are all
hex-named directories) and the fallback (the former whole-entry copy) must
be revisited.
