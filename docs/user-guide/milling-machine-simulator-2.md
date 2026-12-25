# Testing in Milling Machine Simulator 2

The game Milling Machine Simulator 2 has a "Five-axis CNC mill": a horizontal
mill in the layout of a Grob G550. CamCraft has a machine file for it and
posts its programs with the Fanuc post. This guide tells you how to post a
program, how to run it in the game the first time, and what to check. The
work is issue #7522. Tell us there what you see.

CamCraft has not been run against the game yet. Treat each program as
untested until you have run the air-cut kit below.

## The machine

- **Machine file:** `Horizontal 5-axis A/B (G550-style, MMS2)` in the
  machine library (`assets/machines/horizontal-ab-5axis-g550style.mch`).
- **Axes:** the spindle is horizontal, along Z. X is horizontal, Y is up.
  The table sits on a swivel arm (A, about X, -45 to +225 deg). The rotary
  table (B) rides on the arm and turns without end.
- **At A0 B0 the table faces up.** B then turns about the vertical line (Y).
  At A90 the table face looks at the spindle.
- **Travels:** X 510, Y 825, Z 1350 mm (the numbers that the game shows).
- **Control:** Fanuc-style G-code with 5-axis tool centre point control
  (`G43.4`). The program states the tool tip in the work offset, and the
  control turns A and B and moves X, Y and Z so that the tip stays on the
  path. The game sets the work offset at A0 B0.

Values that are not known are marked EXAMPLE in the machine file, or are not
stated (see "Open questions").

## Set up the job in CamCraft

1. **Machine:** select `Horizontal 5-axis A/B (G550-style, MMS2)` for the
   setup. Its post is `Fanuc`.
2. **Post option:** in the Fanuc post options (group "Behavior"), set
   **Tool offset words** to **Mounted tool**. The game takes the length and
   the radius of the tool in the spindle, so the post then writes `G43`,
   `G43.4` and `G41`/`G42` with no `H` and no `D` word. With this option
   the post refuses wear compensation: the game applies the full tool
   radius. From the command line: `--option toolOffsetWords=mounted`.
3. **Work offset (WCS):** the program's X, Y and Z must be the game's at
   A0 B0. Turn the setup's WCS so that:
   - WCS X runs along the machine X (left to right as you face the table);
   - WCS Y points up, out of the table face (for a part modelled with Z up,
     WCS Y is the model's +Z);
   - WCS Z points from the part toward the spindle (horizontal).

   Check the WCS triad in the viewport before you post. A part's top face
   is then reached at A90. A 3-axis operation at A0 B0 cuts the face of the
   part that looks at the spindle.
4. **Origin:** put the WCS origin on the B axis (the centre of the rotary
   table) where you can, for example the centre of the stock's top face.
   CamCraft's own index check assumes that the A and B lines pass through
   the origin. The `G43.4` output does not depend on it: the game holds the
   tip relative to the work offset that you set.

## Post

Post as usual and save the program as a `.nc` file. The program:

- starts with `%` and an `O` number, and writes `G21` (mm);
- turns on `G43.4` before the first tilted move, and writes A and B on
  `G00`/`G01` blocks; feed is in mm/min (`G94`);
- writes the A and B angles of the machine (A positive turns the table face
  toward the spindle, see "Open questions");
- lets B go past 360 deg: B takes the shortest way from the last angle, so a
  pass across B 180 goes on to 190, not back to -170;
- between operations, lifts Z with `G91 G28 Z0` and turns A and B back to
  zero. When B stands at 270 or 360 at that point, it turns back by that
  much at the lifted Z.

CamCraft refuses to post, by name:

- an A outside -45..225 deg;
- a cut that would turn A or B by much more than its tool axis changes.
  This happens near A90, where B has no meaning: if a path passes over the
  table's centre line with the tool along it, B must turn half a turn
  there. Split the path or tilt the tool away from the vertical;
- a tilted canned cycle (`G81`-`G89` under `G43.4`).

## Load it in the game

Copy the `.nc` file to the folder from which the game reads its programs,
and open it on the five-axis mill. The game shows the blocks on its screen.

## The first safe test: the air-cut kit

Use the programs in `docs/tester-kits/horizontal-ab-5axis-mms2/` first.
They hold the tip at least 10 mm from a 100 mm cube and never cut. Read
that folder's README for what each program does.

1. Put a 100 mm cube on the table, centred on the B axis. Use a tool of at
   most 10 mm diameter and 80 mm length.
2. At A0 B0, set G54 to the centre of the cube's top face. **For the first
   run, set G54 Y 100 mm higher than the face.** Everything then runs
   100 mm above the cube.
3. Run `indexed_faces.nc` in **single block** with a **low feed and rapid
   override**, if the game has them. Watch each block before you start the
   next one.
4. When the first run is good, set G54 Y back on the face and run it again.
   Then run `tcp_cone.nc` the same way.

## What to check

- **The program loads.** Tell us if the game refuses `%`, the `O0001`
  line, `G43 Z200.` with no `H`, or any other block. Give the line.
- **+A direction.** At the first `A90.` block, the table face must turn
  toward the spindle. If it turns away, stop: the A sign of the machine
  file is wrong for the game.
- **+B direction.** In `indexed_faces.nc`, the `B90.` block brings the
  face of the cube that was at +X (at A0 B0) to the spindle. If the -X face
  comes, the B sign is wrong.
- **Tool centre point control.** In `tcp_cone.nc`, the tip must stay at
  one point while A and B turn. In `indexed_faces.nc`, the four squares
  over the top face (B0, B90, B180, B-90) must lie on the same place of
  the cube.
- **B goes on.** B climbs to 270 in the sides and to 360 in the cone. It
  must not turn back at 180.
- **No collision.** CamCraft checked the tool body against the cube only.
  It does not know the shape of the swivel arm, the table or the spindle
  housing. Watch them when A tilts toward -45 and toward 90.

## What CamCraft does not check here

- `camcraft-sim` cannot read programs with A and B words, so the stock
  simulation does not run on them. The tester kit's tests check the tool
  body against the cube with their own model.
- CamCraft's machine check judges the A travel, the joint branch of each
  move, and X, Y and Z as the program states them (the tip in the work
  offset). It does not judge the positions of the slides under `G43.4`: the
  game turns the tip into slide positions, and CamCraft does not know where
  the rotary centres are. A program that passes can still reach a slide
  limit in the game.

## Open questions

Answer them on #7522. Each answer changes the machine file, and some change
the program.

1. Where is the A axis line from machine zero, and where is the B table
   centre? How high is the table top above the B centre?
2. Which way does the table turn for +A and for +B?
3. What are the rapid rates and the highest feed of X, Y, Z (mm/min) and
   of A and B (deg/min)?
4. Where does the tool change happen? Where is machine Z0: is it the
   retract position, away from the table?
5. Does the game refuse or ignore an `H` word on `G43`/`G43.4` and a `D`
   word on `G41`/`G42`?
6. Does the B display wrap at 360 deg, or does it keep a multi-turn value
   (for example 720)?
7. What is the highest spindle speed, and how many tool pockets are there?
8. Does the game accept `%` and the `O` number line at the start of the
   program?
