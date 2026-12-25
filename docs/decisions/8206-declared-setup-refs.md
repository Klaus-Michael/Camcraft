## #8206 - A declared setup reference is refused by name at every door that reads it

**Decided.** Point 2 of #8206 (point 1 is the operation's own reference, already
on main). An operation's own setup reference keeps the #342 work-offset
exemption. Every row that DECLARES a setup instead is refused by name at the
door that reads it, under one message law (`declared_setup_problem` in
`crates/app/src/posting_review.rs`): a name with a control character refuses
in one line (the rule of #8065, which the load already keeps for setups of
such a name), and a name the document does not hold refuses by name. The
three declared references and their doors:

- a program entry (Pause / Home) at `program_entry::posted_afters`, the
  post's own door for entries: a gone setup refuses the entry before it
  folds into any operation's gap;
- a pattern folder at the top of `posting_pattern::refusal`, which the
  post's plan and the verification gate's pattern clause both read, so the
  folder's gone setup is named instead of the member mismatch behind it;
- a DXF profile's sketch in `posting::review_problems` - every sketch of
  the document, cut or not, which the verification report and the post's
  binding gate read - and at the generation door
  (`commands::operation::generate::stage_generation`): an operation that
  cuts it never stages.

The declared references carry no work-offset exemption: #342's exemption is
the operation's own zero, and an entry, a folder and a profile have none of
their own.

**Why.** The issue records three silent wrong answers: an entry folded into
a real operation's gap and posted its pause in the frame of a setup the
document does not hold; a folder surfaced only the member mismatch behind
its gone setup, the wrong cause; and a profile read a stale frame without a
word. The Prime Directive admits no silent wrong answer: the output is
correct or it is visibly refused, by the name of the row that declares the
gone setup. The seven red pins in
`crates/app/tests/mcp_open/missing_setup/refs.rs` record each door: the
entry (pause and home), the control-character entry, the folder, the
profile at the post, the profile at generation with its verification
report row, and the no-exemption law.

**Considered and dropped.**
- Extending #342's exemption to the declared references - a gone setup that
  still owns a work offset keeps posting an entry: dropped, the exemption
  is the operation's own zero and these rows have no zero of their own; a
  work offset owned by a setup nobody holds is exactly the stale-context
  trap the issue reports. Pinned by
  `a_gone_setup_that_owns_a_work_offset_still_refuses_an_entry`.
- One check site for all three rows, at the verification gate only:
  dropped - an entry's refusal belongs to the post's own door
  (`posted_afters`), and a profile must be refused at generation, before
  any toolpath exists. The gate already carries the folder and the profile
  through its existing clauses; the entry rides the post.
- Keeping the folder's member-mismatch refusal as the first word: dropped -
  the wrong cause names the wrong defect; the folder's own gone setup is
  the defect, and the member checks run after it. Pinned by
  `a_pattern_folder_that_names_a_missing_setup_is_refused_by_name`.
- Refusing at load - a file that declares a gone setup does not open:
  dropped, the file is the record and point 1's law already stands: the
  load keeps such a file, and the door that reads the reference refuses it
  by name. A setup deleted after the save must not brick the document.

**Cost to change later.** Small: one function holds the message law and the
exemption choice. Giving the declared references a work-offset exemption
later is a short diff there, and the pins above are the ones that turn red.
A new kind of declaring row adds one call site with its kind word.