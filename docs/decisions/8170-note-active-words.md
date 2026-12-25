## #8170 - One active-comment rule for note() on every guarded post and for Explain

**What was decided.**

1. The PRELUDE (`crates/post/src/post/js_host.rs`) states the one rule,
   `ACTIVE_COMMENT`: a comment text that opens with `MSG`, `DEBUG`, `PRINT`,
   `LOGOPEN`, `LOGAPPEND`, `LOGCLOSE`, `LOG`, `PROBEOPEN`, `PROBECLOSE`,
   `ABORT`, `AXIS`, `PYRELOAD`, `PYRUN`, `PY` or `RPY`, in any case, with or
   without spaces between the letters. It is the linuxcnc list of #4152
   plus `RPY`. The prefix words `PY`, `RPY`, `LOGOPEN`, `LOGAPPEND` and
   `PROBEOPEN` take no word end (so `PY` also covers `PYRUN`, `PYRELOAD` and
   `PYIMPORT`, and `RPY0 90 0` or `PROBEOPENlog.txt` is disabled); the other
   words keep it, so `LOGO`, `PRINTER` and `AXES` stay as typed. These are the
   prefixes of #8096's start/end-line rule
   (`^(PY|ABORT,|RPY|LOGOPEN|LOGAPPEND|PROBEOPEN)` after removing whitespace):
   the two paths must agree, and under #4152's premise that the control ignores
   spaces inside the keyword, `RPY0` is the same text as `RPY 0`.
2. The nine posts of the issue (linuxcnc, tormach, tormach-lathe,
   tormach-plasma, grblhal, grbl, grbl-laser, fluidnc, mach3) keep their
   `note()` unchanged and set `var ACTIVE = ACTIVE_COMMENT;` in place of their
   own regex. Explain's `_EXPLAIN_ACTIVE` is the same rule.
3. tinyg keeps its own `msg` rule: it is not in the issue's table, and its
   control reads no LinuxCNC comment words.

**Why.** Ten copies of the list had drifted: only linuxcnc disabled
`pyreload` and the spaced keywords, and none disabled `RPY`. One rule in the
PRELUDE, which every script loads before its own text, makes the posts and
Explain agree and keeps the next word in one place. The change of each post
is one line for one line, so the over-limit `.cps` files do not grow.

**Considered and dropped.**

- **A word end after every word, `PY` included.** That was the first
  revision of this PR. Dropped: #8096's start/end-line rule takes
  `PY`, `RPY`, `LOGOPEN`, `LOGAPPEND` and `PROBEOPEN` as prefixes, so the
  word end left `(RPY0 90 0)`, `(PYIMPORT x)` and `(PROBEOPENlog.txt)` armed
  in a note while the start/end line refuses them, and the issue asks both
  paths to apply one rule. Two pins flip from as-typed to disabled:
  `Python` in `linuxcnc_post.rs` (#4152) and `RPYX` of this PR's first
  revision. The cost is cosmetic: a note such as `PYRAMID POCKET` posts as
  `(- PYRAMID POCKET)`.
- **Changing each post's `note()` to call a PRELUDE function.** Dropped: the
  same rule with more lines changed; a user post copied from a shipped one
  keeps working either way.
- **Sharing the list with the start/end line guard of #8096
  (`program_lines.rs`).** That guard is Rust-side and not on `main` yet; it
  can read the same word list once it lands (open question on the PR).

**Cost to change later.** One word list in the PRELUDE. A post that needs a
different rule sets its own `ACTIVE` again.
