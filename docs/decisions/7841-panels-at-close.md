## #7841 - the panes open where they were when the window closed

**What was decided.** The native window keeps the panel arrangement it
closes with in the per-user panel-setups file (`panel-setups.json`, new
optional key `atClose`), and the next start opens with it while
**auto-load** is on. It is not a named setup and does not show in the
Panel setups list. At the start the order is: the arrangement at the last
close, else the last named setup saved or loaded, else the default. One
that does not read back is named on the status line and the next one in
that order is used. The auto-load check box now reads "Open with the
panels as they were at the last close".

**Why.** The report moved Properties to the left, under the Browser, and
found it on the right again after a restart. Before this change only a
named setup that the user saved or loaded came back at a start (#2339),
so an arrangement made by hand was lost unless the user knew about View >
Panels > Panel setups. #2339 left "whether the last arrangement loads
automatically at the next start" to the worker; keeping the last
arrangement is what the report expects. The file is the setups file of
#2339, so it stays out of the project file and off the undo history.

**A file the start could not read clean is not written at close.** The
close reads the file again first. When `prefs::load_setups` refuses it
(another format, broken JSON, unreadable) or drops an entry with a note,
the close writes nothing and logs why, so the file stays byte for byte as
it was. Writing only the `atClose` key into such a file was dropped: a
file this build cannot parse cannot be edited safely, and a file of a
newer build may give the key another meaning. The cost: after such a
start, the arrangement of that session is not kept.

**A close changes only `at_close`.** Two windows can be open at once. The
close reads the file again, sets `at_close` in what it read, and writes
that; every other value (named setups, the last setup, auto-load) stays as
the file has it at that moment, so a setup that a second window saved, or
an auto-load choice it made, is not lost. With no file, the close writes
this window's own copy. Writing this window's start-time copy was dropped:
it overwrote what the second window wrote (review of this PR). When both
the arrangement at close and the last named setup fail to read back, the
status line names both.

**Dropped.**
- Write the arrangement into the last named setup at close: that would
  change a setup the user saved on purpose.
- Save after each change of the layout: more file writes for the same
  result; a crash keeps the arrangement of the close before.
- A side choice per pane ("Properties on the left"): the panel engine
  already lets each card dock on either side; the gap was only that the
  place was not kept.

**Cost to change later.** Small: one optional key in the setups file, one
call in the native shell's shutdown, and the start order in
`workspace::setups::start_layout`. An older build ignores the key
(serde skips unknown fields of `SetupsOnDisk`).

**Not covered.** The web shell keeps no setups file, so it does not keep
the arrangement either.
