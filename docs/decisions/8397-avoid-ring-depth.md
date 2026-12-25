## #8397 - 2D Contour beside a "Do not touch" item: a piece steps down where stock still stands

**What was decided.** A later piece of a clipped 2D Contour reads the cuts
that the path already posted. A place counts as opened only where those cuts
opened the whole tool disc. Where the lead-in, the walk or the lead-out runs
over standing stock that is more than one stepdown high, the full piece is
cut one stepdown at a time. A keep-down pass link that would run over such
stock lifts to the retract plane, with a note. A lead height on a later
piece stands down with a note, because the link dives to the level there.

**Why.** The first form of the fix read the tool center only. A center that
is 2.9 mm beside an earlier cut has most of its disc over stock that no
level cut, and the triangle of the issue still plunged 12.5 mm deep. The
cuts are read from the posted moves and not from the planned ones, thus a
lead that was dropped or that slopes is never counted as a full cut.

**Dropped.** Sample points on the circle of the disc: a sample can miss
standing stock between two cuts. The cell proof counts each cell that it
cannot prove as standing stock, so an error adds a pass and never depth. A
refusal in place of the extra passes: the part can be cut safely.

**Saved projects.** A 2D Contour that has a "Do not touch" item takes a
scoped salt in its stamp (`stamp_salts.rs`). A path that was saved before
this fix can hold the deep cut, so it reads Stale one time and does not post
until it is generated again. Each such contour is salted, also one whose
path does not change: only the full plan shows which piece an item clips.
Dropped: a new `GENERATOR_OUTPUT_VERSION`, because it makes each saved path
of each operation Stale.

**Cost to change later.** Low. The rule is in `contour_avoid_stock.rs`, and
only `push_open_piece` calls it.
