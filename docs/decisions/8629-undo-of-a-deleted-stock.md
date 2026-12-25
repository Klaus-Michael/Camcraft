## #8629 - Undo of a deleted stock or setup gives back the copy mark and the exact pose

**Decided.** `DeleteEntity` keeps the `CopiedStock` mark of a stock, so a copy is
a copy again after Undo and the hold on a copy that is too small (#7741) stays.
`DeleteSetup` holds its stock and its work zero as two `DeleteEntity` snapshots.
The pose comes back through `model::restore_transform`: the same bits.

- **Why one snapshot:** the setup had its own short list of a stock's facts
  (`StockSnap`). Each new fact of a stock had to be added in two places, and the
  copy mark was in neither.
- **Why the exact bits:** `set_transform` scales the rotation again, which can move
  it by one bit, and the stamps digest the bits (#5787).
- **Dropped:** to add the mark to `StockSnap` only. The delete of the stock alone
  has the same fault, and the next fact would be forgotten again.
- **Not changed:** a project that was saved after such an Undo has lost the mark.
  Its copy reads as a declared stock, as the projects of #7975 do.

**Cost to change later:** none for files, the format is the same.
