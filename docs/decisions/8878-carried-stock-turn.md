## #8878 - An operation on the carried stock goes along with its part

**Decided.** `turn_places` asks one function which stocks say what an operation
on `SrcRef::Stock` cuts (`bodies::standing_stocks`). In a setup that takes what the
setup before it leaves, there can be two: the stock of the setup where the carry
starts, and the block of the setup itself. One of them names the part, and the
second one can disagree:

| Carried stock | Block of the setup | The part is named by |
|---|---|---|
| any | none | the carried stock |
| made from a model | any | the carried stock |
| a box | names a part | the block of the setup |
| a box | names no part | the carried stock |

- A move of the named part takes the places along.
- A move that only the second stock goes with takes nothing along, and the user is
  asked (`LOOSE`).
- The move of a fixture, the paste, the load of an older file and the review of a
  pattern folder read the two stocks.

**Why.** The old lookup gave `Setup2/Stock`. A setup that takes the carried
stock can have no such entity. Then no part was found, nothing went along,
nothing asked, and the old holes posted. The first version of this change read
the carried stock only. A carried box with two bodies names no part, so a place
that went along before stayed behind with no message (review of #8898).

- **A refused carry still names its stock.** The program does not post then, but
  the places must stay on the part: the user can repair the carry later, and
  nothing would ask at that time.
- **A carried stock that is made from a model is what is cut.** The generation
  reads it (#7859). An unused block of the setup made from a different body moves
  no place, and its move asks.
- **A DXF profile keeps the stock of its own setup.** Its face is read there
  (`sketch::stock_face`), so its places ride that stock.

**Cost.** A review of the copies of a pattern folder stores the shape and the
turn of each stock. A file with an older review of such a folder can ask one more
time. A leftover block that is made from a different body gives a question when
that body moves.

**Not in this change.** A box with several bodies, and no block that names the
part, stays silent when the part moves. One setup on `main` does the same: #8906.

**Dropped.** `setup_stock::effective_stock_entity_name`: it gives no name when
the carry is refused, so the places would stay behind with no message.
