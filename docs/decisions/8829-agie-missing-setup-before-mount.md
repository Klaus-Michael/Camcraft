# docs/decisions - #8829

## #8829 - Agie post: the missing setup is named before the mount and machine checks

**What was decided.** The native Agie door asks for a missing setup before the checks that judge the mount and the machine, and refuses with the walk's own reason through `Refusal::of_walk`, so the `missing_setup` finding rides along like every other post door (#8804). The ask is the new `missing_setup` in `crates/app/src/posting_agie.rs`: the first operation of the program whose setup reference names a setup that is gone, in `missing_setup_problem`'s words - the same list and the same text the walk refuses on. It is called in two places: at the top of `checked`, before `mounts::single` and the machine check; and in the one-mount branch of `post_mounts_with`, before the `AGIE_ONE_MOUNT` refusal. Every earlier refusal keeps its own case: a group on two real machines still reads "requires a single mount and setup", and a job on the wrong machine still reads the machine-profile line.

**Why.** The issue's table, from the counted review of #8804: an operation that names a setup that is gone posts on the document's machine, so when only a setup owns the AGIECUT machine the mount or the machine check refuses first - in words that do not name the cause, and the client gets no data line. Both refusals are safe (nothing posts); the finding was the missing half.

**What was considered and dropped.**

- An ungated early ask at the top of `post_mounts_with`, for every door: dropped. The other doors already refuse a missing setup through their walks with the finding; moving the ask earlier would reorder their refusals for a job that has both a missing setup and another fault, which the issue does not ask for.
- Running the whole walk (`program_ops`) before the mount checks: dropped. It would reorder every other refusal of the Agie door (the job name, the op count, the group laws) the same way. The issue asks for the missing setup alone, and `missing_setup_problem` reads exactly that.
- Changing `AGIE_ONE_MOUNT` or the machine-profile text to name the setup: dropped. "Keep each refusal" - the texts stay for their own cases; the missing setup is a refusal of its own, ahead of them.

**What it would cost to change later.** Little: the two `if let` blocks and the one helper. Removing them returns the two jobs of the table to text-only refusals, the state this issue removes.

## #8829 - the agie_native suite stays a root module; the duplicate [[test]] target is removed

**What was decided.** `tests/agie_native.rs` keeps its one place: the root module `f0_agie_native` (`#[path = "../agie_native.rs"] mod f0_agie_native;` in `crates/app/tests/roots/files_a_to_b.rs`). The `[[test]]` block that the first head of this PR added for the file is deleted. The package registers no own target for it.

**Why.** The first head read the suite as unregistered and gave it an own `[[test]]` target. The reading was wrong: the file was already a root module of `files_a_to_b`, and its tests run in the roots target (the counted review's quick plan: the `agie_native` module in `files_a_to_b`, 53 passed). The block put one file in two test targets. The pin `roots_tests::each_app_test_file_is_in_exactly_one_target` fails on it: one file, one target. The review of the first head raised this as a BLOCKER, and the audit confirmed it red then green: the block is the only cause, and deleting it closes the class. The module keeps its coverage through the root target.

**What was considered and dropped.**

- Keeping the own `[[test]]` target and removing the root module instead: dropped. The root module is the older registration, and the roots target is where the other app test files run.
- Moving the file under `tests/roots/` or renaming the module: dropped. No move is needed: the `#[path]` root module already compiles and runs the whole suite.
- Asking for an exception to the pin: dropped. The pin is the rule that closes this class; the fix is the deletion.

**What it would cost to change later.** Little: the deletion is the six lines of `crates/app/Cargo.toml`. If a future change wants an own binary for the suite, the pin forces a choice: remove the root module first, or the file sits in two targets again.