## #7992 - the start/end-line guard refuses a comment that a control runs

**Decided:** the guard of the `programStartLines` / `programEndLines` post
options (`crates/post/src/post/program_lines.rs`) refuses a line with a
`( ... )` comment whose text, with all its spaces and tabs removed and in
any case, starts with one of these words:

| Start of the comment | Why |
|---|---|
| `PY` | LinuxCNC runs the Python text of a `py,` hot comment. Each comment that starts with `PY` is refused, so the other words of this family (`pyrun,`, `pyreload`) and a plain `(PYTHON)` are refused too |
| `ABORT,` | it stops the program in the start or end lines, like the `M2` / `M30` that the guard already refuses |
| `RPY` | LinuxCNC sets the orientation of the later moves from it: a motion state in a comment |
| `LOGOPEN`, `LOGAPPEND`, `PROBEOPEN` | they open a file on the control at a path typed in the line; `LOGOPEN` empties a file that exists |

The refusal names the comment (`comment that the control runs: (py,x=1)`).
It applies to each post that writes these options, as a start line and as
an end line. `MSG`, `DEBUG`, `PRINT`, `LOG,`, `LOGCLOSE`, `PROBECLOSE` and
each other comment still pass.

**Why:** the third finding of the review of #7217 (review comment
4986169715) found that `(py,x=1)` passed and was written as it is. The
guard removes a comment before it reads the words, so the comment text
itself was never tested. The pre-review of PR #8096 found that `(pyrun,...)`,
`(pyreload)` and `(RPY ...)` still passed, and asked for the file comments
to be refused on the safe side. Public sources:

- LinuxCNC remap manual, section "Executing Python statements from the
  interpreter": a `py,` hot comment runs its Python statement
  (https://linuxcnc.org/docs/html/remap/remap.html).
- The same manual, section "Error handling": `(abort, <message>)` stops the
  current program with the message.
- grblHAL wiki, "Expressions and flow control": `(abort, ...)` writes the
  message and raises error 253, which ends the running G-code (build
  20241025 and later) (https://github.com/grblHAL/core/wiki/Expressions-and-flow-control).
- LinuxCNC G-code overview, sections "Comments", "Messages", "Probe Logging"
  and "Logging": a comment is read for active comment syntax; `LOGOPEN`
  opens the named file and empties it if it exists, `LOGAPPEND` opens it to
  add to it, `PROBEOPEN` opens a file for the probe results
  (https://linuxcnc.org/docs/html/gcode/overview.html).

The public manuals do not describe `pyrun,`, `pyreload` or `RPY`. They
were reported during the review of this PR, from a reading outside the
reference material of AGENTS.md. Only the words are refused; no code or
text is taken. `pyrun,` and `pyreload` fall under the `PY` rule, which the
manual's `py,` justifies alone; `RPY` rests on that report only. They are
refused only as the safe side, and the maintainer may drop them.

The spaces are removed before the test, so `( py ,x)` or `(p y,x)` cannot
hide the word. Known over-refusals, each visible and named in the refusal:
`(PYRAMID BOSS)`, `(PYLON)`, `(PROBE OPEN SIDE FIRST)` (read as
`PROBEOPEN...`), `(LOG OPEN x)` and `(R PYLE)` (read as `RPY...`). The user
can reword such a comment. This is the safe side at the safety floor.

**The maintainer can loosen:** the refusal of `LOGOPEN`, `LOGAPPEND` and
`PROBEOPEN`. The review of #7217 said that `LOGOPEN` can continue to pass; this PR
reverses that remark and refuses it
because a typed path can empty or fill a file that the control user can
write. A start line that opens a probe log for a probing program is a real
use, but the tormach and linuxcnc posts already open a probe log through
their `probeLogFile` option, whose file name is checked. If the maintainer
wants it, the three words come off the list, with a
pin that names why they are safe.

**Not changed, already on `main`:** findings 1 and 2 of the same review
(`G28`, `G30`, `G53`, `G10`, `G40`-`G42`, `G80`-`G89`, `M0`-`M2`, `M30`,
`M98`, `M99`, and text after `;`). Commits `b3968f2b93` and `0a7a1a7d07` of
#7217 made the guard an allow-list of words and refuse text after `;`.
`crates/post/tests/script_dialects/program_start_end_lines.rs` pins each of
these words and `M8 ; G0 X0`. A `;py,` hot comment is refused by the same
rule, because text follows the `;`.

**Dropped:** an allow-list of comment words (a plain text comment such as
`(LOAD THE VISE)` is the usual use, and it must pass); refusing each
comment with a comma (`(COPY, NOTE)` is passive); refusing `DEBUG` and
`PRINT` (they put parameter values into a message and change nothing);
`PY,` only in place of each `PY` start (it let `pyrun,` and `pyreload`
pass).

**Not in this PR (older than it, from #7217):** the allow-list passes a
user M code, and some controls run code for one: LinuxCNC `M100`-`M199`
run an external program, a LinuxCNC M code can be remapped to Python or
NGC, and Mach4 M codes are Lua scripts. That is a follow-up, not filed by
this PR.

**Cost to change later:** one regular expression in `program_lines.rs` and
the cases of `start_and_end_lines_refuse_a_comment_that_linuxcnc_runs`.
