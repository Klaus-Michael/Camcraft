## #8605 - A fixture command carries the places of the operations on the body

**Decided.** The commands that move a tagged body (a move, a turn, a locate, a
place on a plate, an edit of a plate or of a mod-vise jaw) carry the stored
places of the operations that cut the body, and mark the pattern folders as
turned, in the same undo step. This is what `MoveModel` does since #8412. What
cannot follow is refused by name.

`BodyMoves` is the only code that writes such a pose, and it makes the carry
when it is made. So a new fixture command has the carry without a call of its
own.

**The fixture route reads no field** (the third review of #8726). Each
operation on the moved body, on a stock that it can be the part of, or on a DXF
profile on such a stock asks for a check (`LOOSE`), and the post is held. A
paste asks when a body that the operation can cut does not lie where it lay at
the copy, with a tag or without one. What can go along still goes along, and
what cannot is refused by name.

- Three finds were of one kind: the code asked "does this operation store a
  place?", and each field that the question did not know gave a silent program.
  The third was the origin of a tilted plane. A typed height, a height from the
  stock, a face of the stock, a boundary and a DXF profile were silent too. The
  comment with the list of the fields is on the PR.
- **An operation that goes to another setup** asks too when nothing names the
  part on one side: the stock there, or the stock that it comes from, is made
  from a tagged body. Its places stay. A paste asks in the same way when the
  stock of its own setup is a different one now.
  Cost: where a stock is made from a tagged body, the user picks the places
  again. Before, they were shifted with no message.
- A box that does not hold the bodies of the old stock asks too, also when the
  document has one part only. Where no body is in the old stock (a document with
  a stock only, a part beside its stock), each other block asks. An equal block at
  the same place asks nothing: that is the setup that was just copied. A place on a
  known part goes on with that part, also when the setup turns it: the part is
  where it was, and the user checks if the operation is still for it.
- With both parts known the places go from one to the other, as before.
- A paste of picks on DXF profiles goes along with the stock and asks: a profile
  rides the stock, which needs no part.
- A fixture command moves no stock. So an operation on the stock is at a
  different place on the part after it, also with no coordinate in it.
- The question stands beside "pick them again" (`REPICK`): a new list of holes
  does not answer it.
- A vise or a plate that CamCraft made asks nothing of the operations on a stock
  beside it. An operation that cuts that plate itself asks when the plate moves.
- **Cost:** one confirmation for each operation, also where all of it went along
  (a Drill on the body itself). A list of the fields that are safe would remove
  it, and would be one more list that can miss a field.

**Why.** A part could be tagged, turned and untagged. The Drill kept its old
hole places, and the post had a copy beside the part, with no message.

**One lookup of the part in a stock** (`turn_places/bodies.rs`, `Part`). The
move of a body, the paste and the load of an older file ask the same function.
There were two before: the one of the moves saw a tagged part, and the one of
the paste and of the load did not. So a Drill on the stock that was pasted, or
loaded, while its part had the tag was beside the part after the untag.

- The part of a stock is the model that it is made from; else the only part of
  the document, as `MoveModel` reads it.
- **A tagged body is a fixture by the word of the user. It is never read as the
  part of a stock, whatever its place or shape.** Three reviews found three
  bodies that a rule from geometry took as the part: a jaw against the block, a
  vise that sinks into it, a clamp that lies in it. A part can stand in each of
  these places too, so no measure can tell them apart. The move of a tagged body
  thus carries no place of an operation on a stock. When no part without a tag
  lies in the stock, these operations ask for a check. This holds also for a
  stock that is made from the tagged body.
- The places of an operation whose source is the body itself go with it: the
  operation names the body, and nothing is read from geometry. They ask too.
- An operation can have a face of the stock as its source. It cuts the part in
  that stock too.
- A copy on the clipboard remembers its part. A tag, a turn or a move before the
  paste cannot hide it.
- A vise or a plate that CamCraft made does not ask, and nothing asks while a
  part without a tag stands in the stock. The other kinds that CamCraft makes (a
  jaw, an accessory, a profile) do ask: a soft jaw can be the part that is cut.

**Which fixture marks the folders**, from the review: each
tagged body, but not a vise or a plate that CamCraft made and that no operation
cuts. The first rule asked if an operation cuts the body now. An operation on
the clipboard is not in the document, and its folder then forgot the turn. The
cost is one question when an imported vise turns.

**A project of an older version**, from the review. The file does
not say that the part was moved after its holes were stated, but the holes are
then on no hole of the part. A hole of a different size or height at the same
centre is not its hole: the drill would be on the wrong hole, or too deep. So
the load reads the holes of an operation whose
part does not lie as imported, and asks once when one of them is on no hole of
the part. Its pattern folder asks for the direction too. A save of this version
states that the holes follow, so a hole that the user typed beside the part's
holes, or whose size or depth the user changed, is asked about one time, in an
older file only.

**Also here, from the review of #8431.** A stored review of a pattern folder
whose rotation is not a unit rotation (a damaged file) counts as no review, and
the folder asks again. All zeros read as "no turn" against each state.

**Dropped.**
- To refuse the tag on a body that an operation cuts: a soft jaw is cut in one
  setup and holds the part in the next.
- To store the pose at the tag and to compare at the untag: a tagged body can
  still be generated and posted, so the answer comes too late.
- To store the pose with each operation and to hold the post when it differs:
  it covers each later command also, but it gives a hold where the holes can
  go along, it needs a new key and a rule for older files, and the places that
  are written are the same in all commands of today.

**Not covered.** In such an older file, other places (a start point, a seed
point): nothing in the part shows if they are right. A turn that put an equal
hole at the old place shows nothing either. A vise or a plate that
CamCraft made, turned while the only operation that cuts it is on the
clipboard: its folder does not ask. A turn of a fixture that an operation cuts
asks for the folders of all setups, one time too many for a folder of a
different part.

**Cost to change later.** Small: one type, three users.
