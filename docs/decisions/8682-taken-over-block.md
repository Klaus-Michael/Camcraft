## #8682 - The sheet and the chuck tick read the block that comes in, and a large mesh error is said

**Decided.**

1. **The setup sheet has the real extent of what comes in, or it says that this is not known.** A setup that takes over
   the stock keeps the copy that `CreateSetup` made, and that copy does not follow its source. The sheet printed the
   copy. It prints one box now, in the frame of the setup of the sheet, as PART ALIGNMENT says.
   - Nothing cut the block: the extent of the block itself, turned. A round bar that turns about its own axis stays as
     wide as it is. The box round a turned box (`effective_stock_aabb`) is not used: it is too large.
   - A setup before cuts it: the program simulation, never past the block.
   - Which block that is, the sheet asks from the simulation's own way of the stock (`stock_sim::route`, #8770). It
     does not work it out a second time. The sheet names the block that the simulation cuts. It says it when only the
     top of a later block counts (its own stock in the same hold), and when the block that the setup stands on is not
     counted (a copy that nobody set).
   - A suppressed cut is not in the program, so it is not counted. A cut in the same hold on a different machine:
     "incoming not known", with the refusal of the simulation, and the uncut block of the setup itself.
   - The simulation leaves a cut out (a wire, a torch, a jet), or it does not read a turned stock exactly (a hull, or a
     model that is cut and then read along a new axis): "incoming not known", with the reason, and the uncut block,
     named as uncut.
   - Nothing is cut, and the simulation does not read the block that the setup stands on (#8830): "incoming not known"
     with both setups by name, and no size. The heights of the setup stand on the one block and the simulation on the
     other.
   - Its grid does not give the sides exactly (a model, a side that was cut, a cut top that was read again along a new
     axis): the numbers, and how far they are known.
   - The block leans: the box is the room that it takes. Where the carry is refused, the sheet is as before.
   - An oracle test turns and cuts the facets itself and compares: three blocks, ten turns, five programs, old and equal
     copies. A second table compares each sheet with `setup_stock::incoming`, through a setup with a block of its own.
2. **The tick "Fit to the stock" of a new chuck reads the same block.** Where the carry is refused (a lathe), it reads
   the own copy, as before.
3. **A known mesh error over 0.1 mm is said.** In a stock that no operation cut yet, a known error is the allowance of
   the seat check. A jaw 0.3 mm in the stock, with an error of 0.5 mm, had only the general line of each imported
   fixture. A second warning names the error now. Up to 0.1 mm nothing changes. No verdict gets looser.

**Why.** The operator clamps by the sheet. The document knows which block comes in, so an old copy is a wrong number.

**Dropped.**

- The turning radius, the work box of the read-back and the profile plane also read the own copy. They are not changed
  here (the simulation reads the real block since #8770): with a source that is smaller than the copy, they could accept a program that is refused today.
- A rule of the sheet for the setups that the simulation passes by. #8770 changed the simulation, and the rule was
  then wrong with no message.
- The block with its size and place in the frame of the source setup. In a setup that is turned by 90 degrees these
  are wrong numbers for the operator.
- An answer "I checked the seat" for a clamp between two blanks in one box stock. It would let a held program post.

**Cost to change later.** Small: one function for each reader, all over `setup_stock::effective_stock_*`.
