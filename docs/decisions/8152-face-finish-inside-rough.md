## #8152 - a staged finish Face on the floor its rough cleared is not refused by the raw wall at its tool's edge

**Decided.**

1. When the stock grid read refuses a staged Face (`top_stock::face_top::settle`),
   the Face is staged again from the floor that the cuts ahead cleared
   (`top_stock::face_floor`). The new path is kept only when that floor holds
   the disc that its feed moves sweep; otherwise the first refusal stands. A
   Face that the grid read stages keeps its path byte for byte: the new read
   runs only after a refusal.
2. The proof is one of cover. A flat cutter that feeds at a height clears its
   disc down to that height, up to its flute length. Each cut ahead is read
   smaller than it is: its flat (radius less corner) less 0.03 mm (`SURE`, the
   post's arc fit and rounding, as `rotary_ladder_carve` reads it) and less the
   5 um chord of its arcs. A rapid removes nothing; a move with a pose or a
   vertical-plane arc is not read; a move counts at the higher of its two
   ends; a cut whose flute does not reach the raw top over its floor is not
   read; more than 20 000 moves ahead are not read.
3. The finish is read larger than its tool by the chord and the flattening of
   the swept outline (5 um each), and smaller by 0.06 mm (`FLANK`). Stock in
   that ring at the edge of the tool is met by its flank only: a side cut at
   most 0.06 mm wide, not a bite of the tool's end, which is what the
   stepdown bounds. 0.06 mm is the least round value over
   `SURE + 2 (chord + outline) = 0.05 mm`, so that a finish on the very rows
   of its rough is proved.
   **This is a law change against #7511 (Rotary Flow's stepdown).** That read
   accepts no contact at all: each cut is read `SURE` small and nothing may
   reach into it. This read accepts side contact by the finish's flank within
   the 0.06 mm ring. The stock it meets there may stand up to the full wall
   height (the probe met walls at full height within a few um of the tool's
   edge), and it need not be raw stock: it is whatever stock stands beside
   the floor. The end of the tool still bites no more than the stepdown.
4. A rapid down of the finish gets no ring: it must stop over every column
   that the grid reads under its whole disc (`Floors::proved`).
5. The cuts are those that Rotary Flow's stepdown reads (`rest::prior_cuts`,
   #7511: same setup, solid end mill, bull nose or ball, no compensated
   stretch, no pattern folder, no probe that sets an offset, nothing when the
   program blends the path), less any operation in a 3+2 frame. The read is
   for an upright Face with a stepdown and a Top Z, with no WCS yaw.
6. A Face staged from the floor carries the note `Stock at start: staged from
   the floor that earlier operations cut; stock left beside it may meet the
   tool's flank within 0.06 mm of its edge`. A post whose script or
   options let the control blend the path (`posted_exact::posted`) refuses a
   program that holds such a Face, as it refuses a Rotary Flow stepdown that
   read cuts.
7. The floor read never compares the wall beside the floor with the finish's
   flute or shank. A finish whose flute is shorter than that wall is no longer
   refused at generate (on `main` the grid read refuses it there):
   it generates, and the post refuses it, because verify's shank and holder
   laws find the shank in the uncut stock ("shank/holder at move N collides
   with the uncut stock"). So the refusal of such a finish moves from
   generate to post, with a less direct message; no G-code is written either
   way.
8. Stamp (#3704): a Face that can read the floor (stepdown, Top Z, upright)
   with cuts ahead that can be read digests those cuts' tool numbers (corner,
   flute length) and poses under the scoped salt `face-floor-prior-cuts-8152`
   (`rest::prior_cuts::stepdown_digest`). Such a cache reads Stale once. The
   post options are not in its digest: its post is judged on its note (item
   6), so a post option edit does not make each staged Face Stale.
   `GENERATOR_OUTPUT_VERSION` stays the same: no saved path changes.

**Why.** PR #8162 left this row of the issue open: the rough and the finish
run on the same rows, the tool's edge ends on the part edge, and the rough
leaves the raw stock as a wall that starts there. A grid read pads by a cell,
so it reads that wall. The cuts themselves say that the finish tool lies
inside what the rough cleared, except within float and post tolerances at its
edge; the ring of item 3 is that tolerance, stated.

**Head against main.** A random probe (480 cases: box stock, a part, a second
block, Face rough and Face finish of random sources, tools, stepovers,
stepdowns, floor stock and Top Z) compared this branch with `main`
4750cdd5b5: 137 post the same path (byte for byte) on both, 260 are refused
on both, 1 was skipped (its rough did not generate), none that `main` posts
is refused or changed here, and 82 that `main` refuses post here. Each of the
82 was checked by an independent exact read (point-to-segment distances from
the rough's moves, no polygon and no grid): no bite over the stepdown under
the tool within 0.061 mm of its edge (worst: 0.000 mm over), no rapid with
material over its tip under its whole disc (rim included), no cut under the
part top. Material in the ring of item 3 was met in most of them (deepest
sample 0.059 mm in from the edge): that is the side cut that item 3 accepts.

Known limit (errs to refusal): the retry proves only some of the cases where
the rough and the finish run on the same rows. Deeper roughs (an
independent probe: 8 of 10 proved at a 1.397 mm wall, 0 of 6 at 3.0 mm), and
finish tools more than about 0.005 mm larger than the rough's, stay refused.
The cause at depth: the finish's rapid down stops 2 mm over its Top Z. Over
a deeper rough that is under the raw top beside the floor, and a rapid gets
no ring (item 4), so the grid's padded read of the raw wall under its whole
disc refuses it. Giving rapids the ring would relax item 4, and lifting the
stop over the raw top would change the Face's links; neither is done here.

**Dropped.**
- Shrinking the grid read by its padding (as PR #8162 recorded): it reads less
  than the stock under the tool where raw stock stands within a cell.
- A finer grid: a wall on the very edge of the tool is read by any grid that
  pads.
- No ring (`FLANK` 0): a finish on the rows of its rough can never be proved,
  because the cuts ahead are read 0.03 mm small.
- Running the floor read first: it would change the programs of Faces that
  `main` posts.
- The post options in the Face digest (as Rotary Flow has): each staged Face
  after a rough would read Stale at each post option edit, also when it did
  not read the floor.

**Cost to change later.** Small: the read is `face_floor.rs` and its one
call in `face_top::settle`; `FLANK` is one constant. The sweep of the cuts
ahead runs only after a refusal.
