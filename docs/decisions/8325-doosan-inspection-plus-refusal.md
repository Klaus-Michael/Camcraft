## #8325 - Doosan DNM Inspection Plus: refuse measured touches and probe results by name

**What was decided.** In `assets/posts/doosan-dnm.cps`, when `probingStyle` is
`"inspection-plus"`:

1. `onProbeMove()` refuses any measured touch (`Measure >= 0`) by name with one
   counted warning per program (`refuseInspectionPlusMeasured`) and returns
   without writing `G65 P9811`.
2. `onProbeResult()` refuses any `FOUND` result under `"inspection-plus"` with
   the same counted warning and returns without writing `#190..`, `#3000`,
   `G10 L2`, or `#3006`.
3. Unmeasured seek touches (`Measure < 0`) and protected positioning (`GUARD`
   -> `G65 P9810`) keep their `G65 P9832` / `P9810` / `P9811` / `P9833` blocks.

**Why.** `doosan-dnm.cps` previously wrote `G65 P9811` for measured touches
without populating `#(probeBase + 3 * Measure)` (`#100..`), and `onProbeResult()`
still read `#100..` for the tolerance alarm (`#190..`), diameter errors, and
`G10 L2` work-offset shift. On a real machine, that reads stale or empty common
variables from an earlier program.

No Renishaw Inspection Plus programming manual in this repository confirms the
output macro variables of `G65 P9811` for Doosan DNM Fanuc 0i-MF / 31i-B
(only the hardware MP700 guide `H-2000-5142-02-A` and the `P9814` sample
`docs/evidence/614-dnm5700-sample.nc` are cited). Under the Prime Directive,
the post refuses measured Inspection Plus probing by name and directs the
operator to `"standard"` (`G31`) probing rather than guessing variable numbers.

**Considered and dropped.**

- **Copying `#135..#137` after `G65 P9811`.** Dropped. Not confirmed in a cited
  manual in the workspace; Renishaw Inspection Plus versions/OEMs also differ
  (`#135..#149` vs `#185..#199`), `G65 P9811` in `doosan-dnm.cps` currently
  passes the overtravel endpoint rather than nominal surface with `Q` and is
  followed by `onProbeRetreat`, and `probeBase = 100` would collide with
  `#135..` at `Measure >= 12`.

**Cost to change later.** One refusal helper and two early guards in
`assets/posts/doosan-dnm.cps`; once a cited Doosan/Fanuc Inspection Plus manual
is verified (including nominal surface + `Q` + retract semantics and variable
bounds), the copy can replace the refusal directly.
