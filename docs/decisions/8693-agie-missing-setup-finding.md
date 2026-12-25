# docs/decisions - #8693

## #8693 - Agie post: a refusal for a missing setup has its text, but no `missing_setup` finding

**What was decided.** The two walk calls of the native Agie door
(`crates/app/src/posting_agie.rs`, the `program_ops` call in `checked` and the
`op_streams_by` call below it) now pass their error through
`Refusal::of_walk(world, why)`, the same wrapper the mounts, per-op and
preview doors use. A missing setup in an Agie job is therefore refused with
the `missing_setup` gate problem attached, like every other post door. Of the
two wrapped calls, the `program_ops` one is the one that gives it: it refuses
a missing setup before the `op_streams_by` call below it runs, so that wrap
cannot give the finding today (#8829).

**Why.** The issue was found in the review of #8081: the Agie door called the
walk without `of_walk`, so its refusals went through `From<String> for
Refusal` with empty `gate` and `findings`. The consequence through a client is
bigger than a missing finding: `Refusal::to_json` then yields an empty list,
and `refusal_json` answers `None` for a refusal that "has only its text", so
the CLI script lane printed no data line at all (observed on the baseline:
exit 1, the refusal text on stderr, stdout empty). With the finding attached,
the client gets `{reason, findings}` as the other doors give it.

**What was considered and dropped.**

- Changing `refusal_json` to always print `{reason, findings: []}`: dropped.
  Its contract (#5859) is `None` when a refusal has only its text, and that
  behavior serves every door; the issue asks for the Agie finding, not a
  contract change.
- Wiring the dry hold `gate` (which returns `Result<(), String>`) through
  `of_walk` as well: dropped. The issue names the two walk calls in the post
  path; the hold surface reports no client defect and stays as it is.
- An MCP-client pinning test (beside `tests/mcp/post_findings.rs`): dropped
  for the CLI script lane test in `crates/app/tests/agie_native/hold.rs`.
  The issue asks for a test that reads the finding "through one of the
  clients"; the CLI lane test runs the real Agie example through
  `quality::run`, the same harness as the other Agie tests, and asserts the
  printed line end to end.

**What it would cost to change later.** Little: the two `map_err` wrappers
are additive. Removing them returns the Agie door to text-only refusals with
no data line, the state this issue removes.