## #8660 - After Undo the tool editor shows the stick-out that the tool has

**Decided.** When the holder in the draft is the one on the tool, the draft takes its
gauge length and stick-out from the document. A holder that is picked and not applied
stays in the draft with its numbers, as #8275 wants.

- **Why:** the draft kept the undone number and offered it again as an unapplied change.
  The collision check reads that number.
- **Dropped:** to clear the whole draft on Undo. It would also lose a pick that was never
  applied.

**Cost to change later:** one condition in `sync_tool_profile_ui`.

## #8715 - `seeded` is not copied from the old draft

**Decided.** When the draft keeps the holder that the tool has, `sync_tool_profile_ui` takes the
gauge length and the stick-out from the document and does not copy `seeded` from the old
draft. `reseed_holder_projection` runs on the next line and seeds it from the stored tool.

- **Why:** with the old `seeded` kept, a change of the flute length and of the stick-out in one
  Apply made `reseed_holder_projection` write flute plus shank over the number that was just
  taken from the document (70 mm shown as 57 mm; after Undo 62 mm shown as 55 mm). The holder
  was then listed as unapplied, and one more Apply wrote the wrong number. `main` read the same.
- **Kept:** a change of the tool length alone still seeds the draft again (#3895).
- **Dropped:** to compare the old and the new tool length first; the next line does that.

**Cost to change later:** one removed line in `sync_tool_profile_ui`.
