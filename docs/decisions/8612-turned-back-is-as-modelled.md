## #8612 - A part that is turned and turned back is as modelled

**Decided.** A part alignment that turns and moves nothing (1e-9 mm and
`is_identity_rot`, the limit that linked setups use already) is stored as no
alignment, and a saved one reads as none. The Klartext post writes "PART TURNED
IN THIS SETUP" only when the stated rotation turns the part.

- Why: a turn about the part's centre and its way back left float dust in the
  shift. The record stayed, so the program and the setup sheet told the
  operator to clamp a turned part, and a sketch boundary, a wire job and the
  field view of two setups refuse a setup that has a record.
- `setup_align::stored` is the one place that each reader goes through, so a
  project that was saved with such a record is right too. An operation that was
  generated with it reads out of date once and is generated again.
- A setup that only moves the part keeps its alignment (sheet, stream), without
  the note about a turn: the preset holds the shift.
- Dropped: a check in each reader (eight places, the next one forgets it); a
  clean-up when a project opens (it changes a file that nobody edited).
- Cost to change: one limit in `setup_relative::is_still`.
