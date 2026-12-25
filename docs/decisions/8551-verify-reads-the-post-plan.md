## #8551 - Verify runs the post's own plan of the program

**Decided.** The program gate (`posting::verification_report_by`) has one more
clause, `program_plan`. It runs `posting_streams::prepare`, the plan that the
post makes, and reports its refusal. Each Pause or Home entry of a setup that
is not in the document is also a `missing_setup` problem, one for each entry.

**Why.** The post reads its plan after the gate. A program that only the plan
refuses passed the gate, and `verify` answered `ok: true`. The plan refuses:
the tool numbers, the family of each operation, two after-actions in one gap,
an entry before the first operation, Go home at a setup change, a pattern
folder, and the inputs of each section. One call to the plan closes all of
them, and a later refusal in the plan is in the gate at once.

- The files are grouped as the mounted posts group them. An explicit post
  script joins more setups in one file, and the post still checks that itself.
- The clause is silent when the walk of the program refuses (an operation
  that is not generated): `verify` says that already.
- A text that the gate has already is not added again.

**Dropped.**
- To check only the entries in the gate: the other refusals of the plan stay
  open.
- To move the plan before the gate in the post: `verify` still does not see
  it, and the order of the refusals changes.

**Not covered.** Three checks run only when a file is written, and `verify` does
not have them: one work offset for two placements, a post that does not serve
the machine kind, and the lathe door of the post (#8606).

**Cost.** The gate plans the program one time more. It keeps no records.
