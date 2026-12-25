# 8766 - verify names one cause once, and reads the script options once per mount

## #8766 - one finding per cause in verify, and the script options read once

**Decided.** Two changes in the post door of `verify`
(`crates/app/src/posting_doors.rs`, with one helper in `posting_mounts.rs`),
both from the issue's reading of the #8675 review threads at
`posting_doors.rs`:

1. An unreadable default machine file gives **one finding**, not two. The
   gate's machine clause keeps its finding (the `machine_limits` one that
   names the setups and the operations - #2321's own refusal by the file's
   name). The door's `program_plan` "post blocked - ..." duplicate is
   dropped where the gate's machine clause already words the same refusal
   (the new `default_machine_finding` helper dedups on the shared refusal
   text). Where the gate is silent - no operations to judge, or the program
   cannot be read - the door still words it, so verify never passes what
   the post would refuse. The post itself still refuses by the file's name
   at the post (#2319, #8606): unchanged.
2. The door reads the options of the script **once per mount**: the
   stored-option check and the trunnion index check consume the same
   `Value`, and the script is parsed once for both instead of twice
   (`preview::indexes` was the second read; the door now inlines the same
   predicate on the options it already read).

**Why.** The issue expects one finding for one cause, and calls the double
options read a cost. Of the two findings the gate's machine-clause one is
the more informative (it names the setups and operations that need the
default machine), and #2321 put that refusal there on purpose.

**Dropped.**
- Keeping only the door's "post blocked - ..." text and dropping the
  machine-clause finding: it loses the setups/operations the refusal
  names, and it would mean editing the gate that every gate consumer
  reads.
- Removing the door's machine check entirely: when the gate has nothing
  to judge, verify would answer `ok` for a program the post refuses - a
  silent pass the Prime Directive forbids.
- Changing `preview::indexes` to take the options instead of reading
  them: the post path keeps its own single read inside `preview::gate`;
  only the door's duplicate call goes.
- Observation, not fixed here: the post path (`post_script_body_with` and
  the `indexes` read inside `preview::gate`) also reads the script's
  options twice per post. The issue names the verify door's threads
  (#8766 was found at `posting_doors.rs` lines 71, 82 and 84); the
  post-path duplicate is a separate cost with no wrong output, and
  changing the post path is out of this issue's scope.

**What it would cost to change later.** The dedup keys on the gate's
finding ending with the door's raw refusal text. A reword of either text
that breaks the shared tail would make verify word the cause twice again
(a duplicate finding, not a wrong verdict, and the post still refuses).
The pinning test
`an_unreadable_default_machine_file_is_one_finding_in_verify` fails first
on that change.