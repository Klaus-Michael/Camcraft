## #8906 - A part that moves on a box stock asks, also with a second body

**Decided.** When a body with no tag moves (`MoveModel`), each operation on a
stock that names no part, and that the body can be the part of, asks for a check
(`LOOSE`). The post is held until the user confirms. The places stay.

**Why.** A box stock with several bodies names no part. So `MoveModel` does not
move the box, and the places on it stay behind. The question was asked for a
tagged body only (#8605). A Drill posted its old holes, with no message.

- **Which body can be the part.** Each body that has a share of the box: it lies
  in it, or it stands out of it. When no body is there, each body can be the
  part. A body that is away from the box, or only touches it, asks nothing while
  a different one is in it. The boxes of the bodies decide, before the move.
- **The places do not go along.** Nothing shows that the body is the part, and
  the box stays. With one body in the document the box goes along, as before.
- **The rule reads no field** (as in #8605). An operation with no stored place
  asks too: its stock is at a different place on the part now.
- **A box that goes along can ask too.** A tagged body is in the box, and the only
  body with no tag is beside it. The box and the places leave the body that can be
  the part.
- **The carried stock has the same rule** (#8878). A setup that takes a box which
  names no part asks. When the setup has a block of its own that names the part,
  that block says it, and the places go along with no question.

**Cost.** One confirmation for each operation on such a box, for each move. A
second body that has a share of the box asks too when it moves, also when it is
not the part.

**Dropped.**
- To take the only body that lies in the box as the part, and to move the box
  with it: `MoveModel` reads the number of bodies, and a change of that moves the
  stock of documents that are right now.
- To ask for each body that moves: a body that is away from the box would hold
  programs that are right.

**Not covered.** A body that moves into the box from outside, while the part is
in it: its place before the move decides.
