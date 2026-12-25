## #8210 - Rotary Guided takes the bull nose again (part 1)

**Decided (recommended option taken unattended).**

1. **The refusal of #8120 is lifted.** Rotary Guided's tool door
   (`tool_law::ROTARY_GUIDED`) offers the bull nose again, and the
   generator door (`tool_law_guided::guided_cutter`) seats it like the
   flat end mill. The refusal's record is #8120's decision entry
   (`RECOMMENDED.md`, v0.33.0, "#7523 slice 3", item 7), gathered at
   the 0.33.0 cut; it still says the bull nose is refused, and this
   file supersedes that item.
2. **Why it is safe now.** #8120 refused the bull nose only because the
   verifier read a false `Gouge` on its corner on a turning pass (#8168).
   #8190 reads each leaning interval on the cutter's core at the true
   depth. The bound and its proof are in #8168's entry (`RECOMMENDED.md`,
   v0.33.0). The
   kernel's seat and its proof are unchanged: they already proved the
   bull nose on every part of #8120's motion suite. Nothing in the
   verifier changes here.
3. **The short flute stays refused by name.** A bull nose whose flute
   length is under its corner radius has its flute top as a sharp rim on
   the corner's slope. #8190 keeps the radial reading for that stack
   (`posed_erode::eroded` returns `None` when `top < cr`), so the false
   `Gouge` of #8168 can still happen there. The door reads the same two
   numbers that the verifier's stack is built from (`Tool::flute_len`,
   `Tool::corner_r`, through `Tool::geom` and `Cutter::of`). A flute that
   ends exactly at the corner's top is taken, as #8190 erodes it exactly.
4. **Pins** (app, `rotary_guided_flat_tool.rs` and
   `rotary_guided_flat_tool/bull_nose.rs`):
   - the #8168 program (BB-0600-R1, twisted hexagonal bar, tolerance
     0.01 mm) has no `Gouge` and no `EnvelopeUnjudged`, the rest holds
     the post, and more than 100 of its feeds turn;
   - the same program against the bar with its flats raised by 1.5 x the
     allowance reads a `Gouge` at a feed whose pose turns;
   - a flush-flute bull nose (flute == corner) on the twisted bar is
     judged on its real shape (pins #8190's `cr <= top`);
   - the bull nose meets the flat end mill's refusals by name (stock to
     leave, stepdown, lateral shift, pass lead, Do not touch) and the
     post hold;
   - a bull nose with its flute at half its corner radius is refused by
     name through the app; the door's unit test pins the flute shorter
     than, equal to and longer than the corner.

**Dropped.**

- Keeping the refusal: the reason it was made is fixed on main, and the
  probe above shows the #8168 program reads clean.
- Opening the short-flute bull nose: it needs a verifier reading of the
  rim on a turning pass without the radial over-read, which #8190 left
  out on purpose.

**Not in this part.** Rotary Flow's known limit (#8210 part 2) follows
#8119 and is not touched. The held flat-end rim dip (#8197) is a separate
limit; the flat end mill on Rotary Guided is unchanged. For a small
corner the gap is of the same kind as the flat end mill's: #8197's row
reads a bull with corner 0.02 clean up to 1.25 x tol on a held lean, the
flat end mill (already on main) up to 1.41 x.

**Cost to change later.** Small: one tool kind in a door list and one
guard in the generator door.
