## #7969 - Scratch folders of the app tests that start an executable

**Decided.** The app integration tests that run an executable from a
hand-made install folder (`default_machine_missing` with its
`disk_recovery` child, `mcp/machine_setup_post`,
`klartext_builtin/axis_top_traverse`) take their folder from one shared
helper, `crates/app/tests/scratch_support/mod.rs`:

- The folder is under one run root of the test process inside
  `CARGO_TARGET_TMPDIR` (`target/tmp`). Only when that folder cannot be
  made (a test binary moved to another host) does the root go to the
  system temporary directory (`TMPDIR`), under `camcraft-tests/`.
- The executable is hard-linked into the folder. A copy is made only where
  a link fails (another file system, a file system without links).
- A `Scratch` guard removes its folder on drop, so also when the test body
  panics. The run root and its lock file are removed with the last guard
  of the process. When the root cannot be removed (permission denied, a file
  in use), its lock file stays too, released: the sweep finds a root only by
  its lock file, so a later run tries again. The drop and the sweep share one
  function for this order.
- A killed process runs no drop. Its run root keeps a lock file (`<root>.lock`
  beside the folder) that no live process holds. The first `Scratch` of a
  later run sweeps the base folder: it reads only entries named
  `camcraft-scratch-*.lock`, skips a lock file younger than 60 s (its maker
  may not hold it yet), and removes a root only when `File::try_lock` on its
  lock file succeeds. A root whose lock a live process holds is never
  touched; nothing else in the folder is read.

**Why.** The issue: a per-test copy of a 150-290 MB executable in `/tmp`,
left behind by each killed or failed test. `target/tmp` is on the file
system of the built executables (so the link works and no bytes are
written), `cargo clean` empties it, and it is outside `/tmp`. The lock file
is the cross-platform liveness mark that std gives without a new dependency
(`File::lock`/`try_lock`, Rust 1.89; MSRV is 1.95): a process id check needs
platform calls and is fooled by reused ids, and the OS releases a lock of a
killed process on Linux, macOS and Windows alike.

**Windows (read from the code, not run).** Windows probably refuses to
delete a link to an executable image that is still running. `disk_recovery`,
`machine_setup_post` and `axis_top_traverse` link the test executable itself,
which runs until its suite ends, so there the drop may fail (it ignores the
error) and the folder may stay after a passing run, until a later run sweeps
it. The `camcraft-cli` link of `default_machine_missing` is not affected: its
process has ended before the drop. A link that stays adds no bytes.

**Considered and dropped.**
- `tempfile::TempDir`: removes on drop but not after a kill, and places the
  folder in `/tmp`, where a link to `target/` fails across file systems.
- Running the executable in place: these tests check the behaviour beside
  the executable (a missing default machine file next to it, a data
  directory beside it), so the executable must be in the hand-made folder.
- A symbolic link: the asset lookup resolves links to the real file (#3028),
  so a symlinked executable would read the shipped assets, not the test's.
- A sweep by age only: it would remove the root of a long live run.
- A sweep in `xtask` (gate start): `xtask/` is a process file; the test-side
  sweep covers the case without it.

**Not in this change (follow-up, not filed).** About 500 files in
`crates/app/tests` make small per-test folders in the system temporary
directory with `std::env::temp_dir()`; several do not remove them even on a
pass (one run of the `mcp` suite leaves 36 folders, 64 MB). They honour
`TMPDIR` already. Moving them to `Scratch` is mechanical, file by file.

**Cost to change later.** The helper is test code only. Another base folder
or another liveness mark changes one file; the pins in
`crates/app/tests/default_machine_missing/scratch_pins.rs` and
`scratch_leftover_pins.rs` state the contract.
