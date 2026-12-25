# 8854 - verify fallbacks: where the moved helper goes

## #8854 - the default machine finding moves to its caller's file

**What was decided.** The `default_machine_finding` helper of #8766 (the
one-cause default machine finding of `verify`) moves from
`crates/app/src/posting_mounts.rs` to `crates/app/src/posting_doors.rs`,
as a private `fn` there. `posted_machine_for` and `machine_problems` are
imported from `mounts` (`pub(super)`, visible to every descendant of
`posting`).

**Why.** Its one caller is the per-mount loop of `problems()` in
`posting_doors.rs`, and `verify_report` itself is re-exported from that
file (`pub use doors::verify_report`). Moving the helper there needs no
re-export path and keeps the reading order whole. `posting_mounts.rs`
drops from 405 to 394 lines, under the 400-line law.

**Considered and dropped.** Moving it to `posting_default_machine.rs`
(the issue's other option). That file has no reach on
`posted_machine_for`/`machine_problems` without a re-export through
`mounts`, and the helper words what the door says once, so it reads best
at the door.

**Cost to change later.** Trivial: move the function back or onward; the
two imports travel with it.