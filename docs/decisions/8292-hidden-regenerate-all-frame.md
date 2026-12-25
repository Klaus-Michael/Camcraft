# 8292 - the hidden Regenerate all pin samples each round before the poll that can land it

## #8292 - sample the hidden poll state before each wake

**What was decided:** `run_hidden` (`crates/ui/src/hidden_poll_tests.rs`)
samples the state before each wake instead of after it. No assertion, no
expected value and no test body changed.

**Why:** the v0.33.0 cut gate (release tier, tip
`3c82b8ded4cc0ff2c51d1e14b31c714a2a8e28a7`) failed
`a_hidden_regenerate_all_lands_every_round_without_a_frame` with
`the next round started without a frame: rounds {2}`: only round 2 was
observed. One wake polls the workers, lands the finished round and stages
the next round in one call, so a sample taken after the wake misses every
round that finished before it. Round 1 is staged by `regenerate_all()`
before any wake exists. On a loaded cut runner the test thread was starved
between `regenerate_all()` and the first sample; round 1 landed inside the
first wake, and the pin saw only round 2. The failed run left the poll
loop through its normal exit (the timer stopped), so every round landed
without a frame: the mechanism was correct and the observation raced.

Evidence:

- The pin came from #7432 (`2ac4844baf`, 2026-12-16), and the mechanism
  files (`gen_batch.rs`, `gen_batch/watch.rs`, `hidden_poll.rs`,
  `regenerate_actions.rs`) are unchanged since. The v0.32.0 cut
  (2026-12-15) predates the pin, so the v0.33.0 cut was the first cut
  gate to run it. No later PR changed the mechanism.
- Alone: 5 of 5 green (0.11-0.29 s each). Under 8-way parallel load on
  the dev host: 200 of 200 green. Post-merge gates on the main tips
  `005b715b` and `2cb19bd7` (2026-12-22): green.
- The release tip and `main` carry identical files for the pin and the
  mechanism, so the fix on `main` addresses the code the cut gate ran.

**Considered and dropped:**

- Holding the first round with `hold_batch_for_test` and sending it back
  from the sample: deterministic, but it bypasses `regenerate_all()`, so
  the pin would no longer name the user path it pins.
- Loosening or removing the `rounds.len() >= 2` assertion: not allowed
  without proof, and not needed - the behaviour the pin describes (every
  round lands without a frame) was never broken.
- A change in `gen_batch.rs` or `hidden_poll.rs`: no defect was found
  there. Every round was staged and landed by the timer, as the pin
  requires.

**Cost to change later:** none. The helper keeps its signature and every
assertion stands. A round staged by the synchronous submit-failure path
inside one `run_batch` call is still not sampled between staging and the
next poll, exactly as before this change.