## #8305 - Workholding of a later setup stands at the machined stock

**Decided:**

1. **One reader for each fit.** `held_stock::held` gives the body that the setups before it leave, and
   `held_stock::box_to_hold` its box. The vise, the parallels, the mod vise and the chuck read it. Before,
   each of them read the setup's own copy of the raw block. *Cost to change:* one module.
2. **Not known is refused, never replaced by the raw block.** The refusal names the operation that has no
   current toolpath. Only the operations ahead of the setup count, so an open operation in the setup itself does
   not stop a fit. *Dropped:* a fit to the raw block with a warning, because the fixture check then judges steel
   in the wrong place.
3. **The jaws close on the section between them**, from the seat to the jaw top and as wide as the jaws. A wider
   shoulder above the jaws does not open them. A cut that ends exactly on the far face leaves a film of no
   height; it is no material here.
4. **A part whose weight is not over its lowest face is refused**, because it tips and its place is not known.
   Parallels need the same height over both bars. The way out is a placement by position.
5. **One rule for placed steel: the geometry as it stands.** In a setup that takes over stock, what carries the
   part is the top of the parallels that stand on the vise floor, else the floor. A gap over it, steel past it, a
   jaw that does not touch within 0.02 mm, parallels off the floor, a tilted vise or a stock that cannot be read
   hold the post (gate kind `carried_fixture`). *Dropped:* a match with the raw block. It let the same crash
   through when the vise was moved by a hair, or when the earlier setup was cut deeper after a correct fit.
   *Dropped:* a warning for those cases, because the program is unsafe then.
6. **The user can say that the part hangs in the jaws** (parallels taken out). The word is stored on the fixture
   as an optional key (`hangs`) with the setup, the stock, the jaws, the parallels and the poses. A change of one
   number ends it. It covers the height only, never a jaw that does not touch. No file version step: an older
   build ignores the key and has no such hold.
7. **The piece with the part is held.** A frame that is cut free is not in the next vise. When the piece cannot
   be told (two parts in two pieces, a part over two pieces, no part), the fit is refused and the post is held. A
   frame on tabs is one piece with the part. The #321 check still reads the whole stock, so a jaw that stands
   where the loose frame was is refused; the way out is a stock of the setup's own.
8. **One function says who carries the part** (`seat_check_carriers::who_carries`). Shown to carry it: a vise, a chuck
   or a mod vise that has it, a plate, a block, parallels or a nest floor that touch it from below, and what one of
   these stands on. A mesh or a step block with steel right under the part can carry it, at a height that nobody
   knows: that is a warning which names each lower plate and its gap. Nothing else excuses a low plate: not a clamp, a
   stop, a plain soft jaw or a fixture beside the part. With nothing shown to carry the part, the post is held.
   *Dropped:* to let any unknown fixture end the hold, because a normal clamp then hid a plate that was too low.
   A mesh that cannot be read (it is open) may have steel there: a warning, never the proof and never the fault.
   In a vise with soft jaws both sides are judged: the face of a soft jaw, the wall of its nest with twice the
   clearance as play, and the bare jaw of the vise on a side that has no soft jaw. A block between the jaws lifts the
   part as parallels do. "Seat on the stock" lifts a plate or a block by what was cut off under the part or by 10 mm at
   most. A larger gap means that a fixture is missing, so no move is offered.
   **Limit:** a gap between a carrier and what is under it, and whether the part tips on the carriers that touch, are
   not judged. Both give a warning in the Issues and in the post. The rule for them is #8329. *Why split:* the size of
   this change.
9. **A spare vise is a note.** It has no stock over its jaw opening at any height. It goes up with the vise that
   holds the part. **An imported fixture is a warning:** nothing says where its seat is.
10. **Nothing moves by itself.** An older project opens unchanged. `SeatFixture` (Issues: "Seat on the stock",
   MCP: `seat_fixture`) moves the vise, its parallels, a chuck, or a plate with its mod vise, in one undo step.
   The parallels keep their height: they are real bars.
11. **A setup with its own stock is not changed.** It is fitted to the block that the user stated for it.
12. **Exact faces only.** The rule reads faces to 0.02 mm. A stock body that knows its side faces to a grid cell only
   (the field engine, which no release build uses, or an open stock mesh) is refused by name, with the cell size.
   *Dropped:* to widen the tolerance to a cell, because a real gap of that size would then pass.
13. **An uncut stock is its real body.** When no operation cut the taken-over stock yet, a bar is read round and a model
   stock with its own shape. *Dropped:* the box round the stock, because a block in the corner of that box touched
   nothing and still counted. A part that touches its carriers in a line only (a bar that lies on a plate) is a
   warning by name, not a hold: it needs a vise or a V-block. A vise that grips the bar has no such line. The turn into
   the setup must be square; otherwise the stock is not known and the fit is refused. **Limit:** a lying bar that an earlier setup
   cut has no exact round sides in the simulation (#8363). A fit to it is refused by name, and a placed vise is
   judged to one grid cell (point 14).
14. **What cannot be judged can be checked by eye.** The word "I checked the seat" (MCP: `seat_fixture` with `hangs`)
   answers "the document cannot know", never "the document says no". It is offered for an imported fixture, and for
   steel that fits a stock with no exact sides within one grid cell. What is further off is measured and held with its
   number. One word answers one cause: a plate that is lower than the part under an imported vise has its own line and
   its own word. The word uses the same key as the word that a part hangs. It stands for this stock with all that cut
   it, for the parts, and for each fixture with its place, sizes and mesh. A change of one of them asks again.
   *Dropped:* a word with no end, because the same vise is used for the next job; and no number for a stock that is
   known to one cell, because a vise at the raw bar then read as a right one.
15. **Steel in the stock is held, whatever else carries the part.** A carrier that reaches into the part has its own hold
   in the seat check, beside the #321 check. That check reads a stock which an operation cut, so the same scan reads an
   uncut stock for each fixture without jaws.
16. **A word for a height needs jaws that touch now.** The grip is measured where the chuck, the mod vise or the soft jaws
   stand, not where they would go. The key of the word has every size of each fixture.
17. **A fixture is its outline in its own frame.** The box round a turned plate reaches past the plate, so it carried a
   part that was not over it.
18. **One state of the document is judged once.** The gate, the warnings, the Issues and MCP share the answer. An uncut
   stock is read from its own surface, because a grid that is fine enough for every face costs a second.
19. **Contact and interference are judged at the real bodies.** Each jaw of a chuck is read in its own direction and each
   block of a mod vise over its own width: a square block is as wide as a three-jaw chuck in X and Y, and a jaw stood
   in its corner. In a stock that no operation cut yet, each body of a fixture is judged at its place, also the jaws of
   a vise that is called spare. *Dropped:* the rectangle round a section, and the box round a fixture.
20. **A known mesh error is the allowance.** A fixture that was imported with a known error can stand that much deeper
   before it is held. Where nobody knows the error, or the mesh is open and the scan needs a closed one, the check says
   "not checked" and gives no depth. The flats of a round model under a jaw are a warning up to the figure that a chuck
   takes as round. **Limit:** the #321 check of a stock that was cut still judges a fixture with a known error by its box.
21. **The kept answer has each input in its key**: also how exact a mesh is, and the kind of the machine where no setup
   is declared. A test changes the inputs in turn and compares with a fresh judgement.
