# The seat check after its first merge (follow-up of #8305)

1. **A vise that holds nothing is spare only beside another holder.** Else it is held, and "Seat on the stock" puts it
   under the part, turned to a side of the stock when it stands skew. A holder is other steel that can hold the part
   without a vise, **and** that touches the stock itself, not the box round it. What cannot be read does not count.

   | Fixture | Holds the part without a vise | Touches |
   |---|---|---|
   | A vise with the stock in its jaws | yes, by its own rule | its own rule |
   | A vise with nothing in it | no | - |
   | A soft jaw, plain or with a nest cut right through | no: it needs the vise | - |
   | A soft jaw with a nest that has a floor | yes, from below | the floor to the part, 0.02 mm |
   | One block of a mod vise | no: it is a stop | - |
   | Two blocks of a mod vise on their plate | yes | the surface of both |
   | A three-jaw, four-jaw or collet chuck | yes | its surface, or as near as the flats of a round model |
   | A plate, a block, parallels, a rotary subplate | yes, from below; at the side it is a stop | the top to the part, 0.02 mm |
   | A step block | yes, from below | its surface, from below |
   | A strap clamp | yes, from above | its surface, from above |
   | An imported or drawn mesh: a clamp, an imported vise, a zero-point part, a holder for a shank | perhaps; its own line warns | its surface, from any side |

   The surface touches when a point 0.04 mm out of it is in the material. On a stock whose sides are read to a grid cell,
   a step block, a strap clamp and a mesh do not count. **Main's hold stays under this rule:** a vise at a wrong height is
   a spare one only when a chuck, or a carrier under the part, is there too. A strap clamp alone does not excuse it.
   **Limit:** a mesh that is only a stop counts when it touches, because nothing says what it is.
   A setup with no workholding at all is not held, as before. *Dropped:* a warning only, because decision 8 of #8305 holds
   a post when nothing is shown to carry the part; and the box of the stock, because a round one does not fill it. The
   text names the ways out: seat it, delete it, or model what holds the part. With soft jaws at the stock it is placed by
   hand, because its own jaws would stand in them.
2. **A part hangs only in jaws.** "Part hangs here" needs a vise, a chuck or a mod vise that has the part. Over a plate or
   a block with no jaws in the setup, the answer is "Held by something else": something that is not in the model holds the
   part. The post then writes with a warning each time. An answer that was given before for such a plate asks again.
3. **A convex body is judged by its own planes.** Four corners in plan do not make a block: a wedge read as one was held
   where it stood clear. Up to 64 planes are cut exactly; a body with more, or with a hollow, goes to the scan.
4. **The kept answer goes with its document.** A new and an opened document drop it, so the meshes of the closed one are
   let go.
5. **A film gives the stock no size.** A contour that ends exactly on the bottom of the stock leaves columns of no height
   round the part. The seat rules did not count them, but the box of the incoming stock (page, setup sheet, MCP) did.
   Both use one number now: 0.02 mm. It is over the rounding of a carried height and under each floor that a program
   leaves on purpose. *Dropped:* 0.05 mm, because the seat rules would then pass a gap that they hold now. A tool, a
   holder and a rapid are judged against each column as before.
6. **Jaws on a thin floor are named.** When the jaws hold less than 1 mm of steel and the part stands more than 0.5 mm
   behind it, the seat check warns with both numbers. It is a warning and no hold, because the seat rules ask no least
   grip height of any vise. Plain soft jaws in the vise say it too. When the faces cannot be read, that is said.
   **Limit:** built-in vises only; a chuck, a mod vise and a nest do not say it.
7. **A small step in the jaws is a full grip.** 5-axis jaws press their teeth into straight sides over a few mm. A jaw that
   is itself low asks for half of its own height, not for 1 mm. The steel there must also be 1 mm high or more in all,
   with what stands above the jaw: a side goes on above it, and a floor ends in it. A jaw with a dovetail lip has sloped
   flanks behind its edge: the seat check gives the numbers of the edge, says that it does not judge flanks, and "I checked
   the seat" answers it. **Limit:** a dovetail cutter
   takes nothing off the stock that the next setup takes over, so the foot stays straight there.
