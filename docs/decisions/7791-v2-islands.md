## #7791 - V2 2D Pocket and 2D Offset: islands and several pockets

**Decided.** Under DEBUGGING V2 PATHS, 2D Pocket and 2D Offset plan each
picked pocket with its own entry, and a pocket with islands by full circles
along its centre line. The path stays held at the post, as each V2 path. The
maintainer session ordered the issue (coor seq 166847, 168044).

- **Several pockets.** Each outer outline with the islands that stand in it
  is one piece. The pieces are cut one after the other, in the order of their
  lowest X, then Y, and joined by a rapid at the clearance plane. If one piece
  is refused, the operation is refused: no operation is cut in part.
- **Without an island** the offset rings of #7786 stay as they are.
- **With an island** a ring opens its channel at the full width of the tool.
  Thus the pocket is cut by circles in place of rings: the pocket is the union
  of the largest discs that fit in it, and their centres are the centre line
  (Blum 1967; Elber, Cohen and Drake 2005). A helix opens the widest disc.
  Half circles grow it to the walls. Then each circle stands at most one step
  further out than the one before it. One lap follows on the finish allowance
  of 0.2 mm, and one climb finish lap with arc leads on each wall and island.
  The note of the path says that circles were cut.
- **The load.** The contact angle is read off the moves by geometry
  (`v2_contact.rs`): a point outside the rim is in material if it is inside
  the walls and no earlier cut came nearer to it than the tool radius. The
  meter on a grid (`quality::measure`) reads a straight move each 0.3 mm and
  was up to 13 degrees low (review of #8805), so no V2 limit rests on it here.
  The limit is the angle of the stepover on a straight wall, at least 90
  degrees, plus 2 degrees for the points on the rim. The planner
  makes the step smaller (six tries, factor 0.8) and refuses the pocket if no
  step is in the limit: the refusal names the least angle that was read, and
  its place. The helix, and the flat circle that closes it, cut
  into solid material and are not in this reading.
- **The proofs**, each on the moves that are given out: no move past a wall or
  an island (0.008 mm), each plunge in cleared material, and no material left
  where the tool can reach. A proof that fails refuses the operation by name.
- **Refused by name:** an island so near to a wall or to another island that
  the tool and the finish allowance do not pass between them (the channel
  beside it closes, and the tool would cut there at full width: 176 degrees
  in a trial), a sharp outer corner beside an island (117 degrees in a trial;
  sharp inside corners are #7792), a pocket that the finish allowance or the
  tool splits, a stock to leave that closes a passage, no room for the helix
  or for a lead. The old planner plans these pockets.

**Dropped.**

- The trochoidal strokes of the kernel recipe: in a trial it planned one of
  six island shapes, and that plan left 20 to 50 mm2 uncut.
- A change of the kernel stages: the V2 work of one kind changes none.
- Rings with a slot at full width between an island and the wall: a V2 path
  makes no such cut without a word.
