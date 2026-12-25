## #8435 - Defer post record-stream construction past the verification gate

- **Decided:** Split `op_streams_through` into `posting_streams::prepare` (program-level and per-operation validation without allocating `Vec<cnc::Record>`) and lazy `PreparedStreams::build_unit` / `build_joined` / `build_joined_where` builders invoked only after `verification_report_by` passes. In `posting_per_op::post_per_op_with`, build and drop one operation's record stream per emit iteration. In `posting_preview::gate` and `posting_mounts::post_each`, stream-join one unit at a time after the gate passes.
- **Why:** Holding every operation's `Vec<cnc::Record>` stream alive across `verification_report_by` added ~20% peak memory above `verify` during stock simulation. Validating all pre-gate inputs in `prepare` preserves the exact refusal order and messages while keeping record-stream memory at zero during the gate and at one operation at a time during per-op emission.
- **Considered and dropped:**
  - *Build all streams before the gate, drop them, and rebuild after the gate:* doubles stream-build CPU work and still peaks with all streams alive before the gate.
  - *Stream-write `PostedFile` to disk before finishing all operations:* violates the atomic all-or-nothing per-op publication law (`write_all` only after every operation succeeds without warnings).
- **Cost to change later:** Low. `PreparedStreams` is internal to `crates/app/src/posting_streams.rs`, and `op_streams_through` delegates to it as a single source of truth.
