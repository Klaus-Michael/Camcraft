## #7135 - Fanuc-family probing: an end-of-program results summary

**What was decided.** In `assets/posts/fanuc.cps`, `haas.cps`,
`doosan-dnm.cps` and `mazak.cps`, each measure-only probe result (one per
probed axis of an operation with no offset to set) is kept, and the
program ends with a summary of its results - the port of the #7108
summary of `tormach.cps` and `linuxcnc.cps`:

1. The kept range is the user's own choice: the `probeKeepVars` option
   ("first,count", for example "600,20"). Empty (the default): the
   program keeps no result values, writes no variable, and the summary
   names no variable. With a range: each result keeps its measured trip
   (the mean of its touches, section WCS, program unit) and its deviation
   (`#19n`) in the next pair, and the header names the range. A result
   past the count is dropped, and the summary says how many. The parse
   refuses by name at the first lines of the program (onOpen, before any
   cut): a range that is not two whole numbers, a count below 1, a base
   below #200 (`#100-#199` hold the trips and the deviations of the probe
   code) or a range past #999. On Haas it also refuses a range that
   touches #500-#599 (manual H-2000-6222: #500-#519 reserved, #540-#555
   purchased-device variables, #556-#599 probe use).
2. Before the program's end word (`M30`), the program writes the summary
   as comment lines: `(SUMMARY OF <n> PROBE RESULT[S] - <MM|IN>)` and one
   line per result `(R<k> <operation> <axis> NOM <nominal> LIMIT <tol>)`,
   with `MEAS #<m> DEV #<m+1>` after the nominal when a kept range is
   set. The line format is the #7108 one, with `LIMIT` in place of the
   #7108 `TOL <tol> PASS` verdict. A Fanuc-family comment shows its text
   as written - the control puts no `#n` value into a comment - so
   `MEAS #<m> DEV #<m+1>` names the variables that hold the values, and
   the operator reads them on the control's macro variable screen. The
   post writes no `PASS`: the program text cannot see the measured
   values, and after a restart the operator can reset an alarm and start
   at the next operation, so the program can reach the end word with
   kept values this run did not write. The line states the nominal and
   the limit, the operator compares, and with a kept range the summary
   says `(A KEPT VALUE CAN BE OLD AFTER A RESTART)`.
3. The summary ends with `(RESULTS ARE NOT WRITTEN TO A FILE ON THIS
   CONTROL)`. No `probeLogFile` option is declared on this family (below).

A program without a measure-only result is byte-identical to before (no
golden of the app changes). The default program of a program with
measure-only results writes no variable in #500-#999, so the kept
calibration values of a probe package stay as the control left them.

**Why.** The issue asks for the #7108 summary on the four Fanuc-family
posts. The family has no non-stopping display channel (#575: the
published custom macro B documentation gives an operator message only as
`#3000` - an alarm, which stops - or `#3006` - stop with a message; a
plain `( ... )` comment is not shown at run time). The summary is
therefore program text: the operator reads it in the program listing at
the end of the run, and the kept values in the range the user named on
the macro variable screen. The values are written by the control's own
macro assignments when the program runs - the same runtime character as
the `#190..` deviations the posts already write; the post writes no value
at post time, in any pass. There is no preview interpreter on this family
to gate (no `#<_task>` equivalent exists in any of the four posts), and a
comment emits nothing anywhere at post time.

**Considered and dropped.**
- A summary before each tolerance stop (`#3000=1` / Mazak `#3000=21`),
  with `- PROGRAM STOPPED` and the failing result marked `FAIL`, as
  #7108 writes before its `M2`: dropped. On this family the stop is a
  one-line run-time test (`IF[..]THEN#3000=1`, `IF[..]GOTO` +
  `#3000=21`); a comment cannot be conditional, so a static
  `- PROGRAM STOPPED` / `FAIL` there would claim a stop that an
  in-tolerance run never makes. The stop text itself names the axis and
  the variables to check (`#3006=1(CHECK PROBE RESULT #190..)`), and the
  end summary is reached only by a run that alarmed nowhere.
- The `probeLogFile` option writing the summary to an external device
  (`POPEN` / `DPRNT` / `PCLOS`): dropped. The repository's record of the
  published custom macro B documentation (the #575 note in `fanuc.cps`,
  `RECOMMENDED.md`) names `DPRNT` / `POPEN` only as external I/O words;
  no word form is in the record (`PCLOS` appears nowhere), and a post
  never writes a word its manual does not list. The summary's no-file
  line carries the statement instead. Where a published manual later
  fixes the word forms, the option and its writes can be added without a
  change to the line format.
- The no-file statement in the program header, as the issue asks: the
  header is written before the stream says whether the program carries
  measure-only results, and an unconditional header line would change
  every program of the family (every app golden of the four dialects).
  The statement rides with the summary, which is written exactly when
  there are results. The kept-range header line is conditional on the
  option the same way, so a program with the default option keeps its
  header byte-identical.
- `MEAS` / `DEV` values in the line text: impossible. A Fanuc-family
  comment shows its text as written, and the post does not know the
  trips - they are measured on the control. The line names the variables
  that hold them.
- A Mazak summary riding the `#3000` message text: impossible. Mazak
  `#3000` numbers 1-20 show a fixed system message (#4344), so the
  family's probe alarms start at 21 and carry no summary text.
- A fixed kept range chosen by the post: the #8272 review found that the
  fixed `#500` base of the first version writes over the probe
  calibration variables of the usual Renishaw package (#500-#503 hold
  the stylus ball radius and the X, Y offsets, Renishaw data sheet 7849
  and TE415) with no option and no warning, and that the Haas manual
  gives #500-#599 to reserved, purchased-device and probe variables
  (H-2000-6222). The range is now the user's own option, and the refusal
  rule above keeps the program off the ranges the manuals document.

**Not confirmed on a control.** None of the four posts was run on a
control in this form. That a Fanuc-family control shows a `( ... )`
comment in its program listing and substitutes no value into it is read
from the published custom macro B documentation's comment convention,
not run. The refusals of #8272 (a malformed range, a range below #200, a
range past #999, and on Haas a range that touches #500-#599) refuse the
overlap the first version left to the user's trust: with `probeKeepVars`
set, a Haas `probeResultVar` or `probeTouchVar` inside the kept range is
refused by name (the tests pin both), and the Haas overlap with the
manual's reserved #500-#599 is refused at the option itself. The other
three posts refuse only the ranges their own probe code and the macro
variable space need (#100-#199, #200 and above, up to #999); the
calibration ranges of other probe packages are the user's own choice on
them, as on the Haas `#190..` choice the posts already place.

**Cost to change later.** The line format is in one function per post
(`probeSummary`); the kept range is one option per post
(`probeKeepVars`, parsed once by `probeKeepRange`). Adding the file
option later touches only the summary functions.

**#8272 rework (2026-12-23).** The counted review of head `c38e60ca`
found two BLOCKERs, two SHOULD-FIXs and two NITs. This record and the
four posts changed as follows.
- BLOCKER 1 (kept results start at #500 with no option and no warning):
  chosen - the `probeKeepVars` option above; empty by default, so a
  default program writes no variable in #500-#999 (the directive's test
  pins it on all four posts), the header names the range when it is set,
  and a result that does not fit is refused by name at onOpen. Haas
  refuses #500-#599, a superset of the directive's #540-#599, because
  the manual reserves #500-#519 and gives #556-#599 to probe use too
  (H-2000-6222); the review's own evidence (data sheet 7849, TE415)
  covers the Renishaw package on any of the four controls. Dropped - a
  post-chosen default range: any fixed range repeats the defect on some
  machine's configuration.
- BLOCKER 2 (`PASS` written at post time): chosen - `LIMIT <tol>` in
  place of the verdict, the restart warning with a kept range, and the
  kept variables cleared of the claim (the summary never names a value
  as measured when the option is off). The false "PASS needs no run-time
  branch" comments in the four posts and in point 2 above are corrected.
  Dropped - clearing the kept variables at program start: the control
  has no documented word form that clears a macro variable safely at
  open on all four controls without writing words the manuals do not
  list (the same record limit as the file option); the warning line
  carries the statement instead, as the directive allows.
- SHOULD-FIX 1 ("Not confirmed on a control" text): corrected above; the
  refusals are recorded there and pinned by tests.
- SHOULD-FIX 2 (no test for the inch title, the 250-result limit, the
  touch guard): added - `the_summary_titles_the_program_unit` (Units
  inch), `a_result_past_the_kept_count_is_dropped_and_counted` (the
  user's count; the 250 cap was the fixed-range bound and is gone with
  it), and the haas touch-guard and kept-collision refusals re-pinned on
  the user's range.
- The two NITs are not fixed here: the option-text range naming is
  carried by the header line and this record, and the doosan
  inspection-plus #100-#102 deviation is on `main`, not from this PR.
  It is tracked and closed on `main` since 2026-12-23: issue #8325 by
  PR #8345 (measured Inspection Plus probing refused on Doosan DNM).
- The four goldens of `crates/post/tests/golden/probe_summary/` are
  regenerated: the review mandates the behavior change (no kept values
  and no `PASS` with the default option), so the golden must move. No
  check is loosened; the directive's own test is added.