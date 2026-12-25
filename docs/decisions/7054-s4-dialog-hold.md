## #7054 - S4: the Post dialog's hold runs on the job, after each settled edit

Slice S4 of part 2 (the post job), after S3b.

**What was decided**

- The dialog's verification line is the `post_hold` of the document, as in
  #7037. It no longer runs in the frame. When the document or a dialog
  input changes, the dialog asks the job for a hold. The hold starts after
  300 ms with no newer change (the debounce), on a copy of the document,
  on a worker. A newer change replaces a waiting hold and drops a running
  one; a dropped worker runs to its end, and a new hold waits for it.
- The cadence is "after each settled edit", with no Check button. The S2
  measurement (collect 0.5 ms, Staged::of 0.6 ms) says that staging fits a
  frame. This is the plan's recommended option (owner decision 2).
- A new verdict, Checking: the line reads "Verification: checking". It is
  never a pass: no Ready on the operation rows, no reason row in the Issues
  card, also when an older reading was a pass.
- The key (the Checks rows' key and the document stamp of S3) is taken in
  the same frame as the copy, not when the hold is asked. An answer is
  kept only if both are still the document's. A reading is shown on the
  dialog and in the card only while its key, stamp and inputs equal the
  current ones.
- A press of Post, a new document and Quit drop the hold. The post is not
  held up by it.
- The reading moves from the dialog to the window state (`PostJobs`), where
  the worker's answer lands. A dialog that opens drops the last answer and
  a hold that still runs, and holds again: no key sees the text of the
  user's own post file, which can change on the disk between two dialogs.
  A file that changes while the dialog stays open is not seen until the
  next change or the next opening, as before this slice. The post itself
  always reads the file.
- The hold stays in the window (as before) when background posting is off,
  for a native Agie job, and for a document that does not copy. Changes
  that Post applies first stay a compare in the frame ("not run").

**Why**

A hold takes seconds on a large part, and the frame must not run a post
(crates/ui/AGENTS.md). A stale answer must never read as the verdict of the
document in front of the user.

**Dropped**

- A hold only at dialog open and a Check button: needed only if staging
  exceeded the frame budget; S2 says it does not.
- Writing a fresh hold result at Post (plan, open decision 5): no, the post
  runs its own checks.

**Cost to change later**

The debounce is one constant (`post_job::hold::DEBOUNCE`). A Check button
adds one control and one call of `Hold::ask`.

## #8720 - Follow-ups of the post window

- **The viewer keeps the script warnings of the file that it shows.** The header note of a
  posted file (`PostView::header_note`) is the not-judged line and the script warnings, once
  each, in the words of the window. The word is "WARNING - see Issues" while the Issues row is
  current and "WARNING - posted file" after the next edit of the document; the hover text is the
  note. The file on the disk did not change, so its warnings still apply. *Dropped:* a second
  field in `PostView` (sixteen literals); the note is one text, as the not-judged line was.
- **A dialog that a refused post brings back forgets the last reading** (`return_dialog` calls
  `hold.forget()`, as a dialog that opens does): the post file can have changed on the disk, and
  no key sees it.
- **A reading counts only while its key and its stamp are the document's.** A pin changes each
  alone (a tool added through the history moves only the stamp; the document machine, written past the history,
  moves only the key).

**Cost to change later:** one function (`header_note`) and one call.
