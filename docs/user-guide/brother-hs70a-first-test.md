# Testing the Brother HS-70A post

The post `brother-hs-wire.cps` ("Brother HS Wire EDM") and the machine
file `brother-hs70a.mch` ("Brother HS-70A") are written from Brother
manuals, not from a running control (#7518). Nobody has run their output
on an HS-70A yet. This page tells the first tester how to check the
program safely, step by step, and what to report.

The sources and the page of each fact are in
`docs/decisions/7518-brother-hs-wire-post.md`.

## What the post writes

A 20 x 20 mm square punch, posted with the default options, is this
program (the golden `crates/app/tests/golden/nc/brother-hs-wire/punch.nc`):

```
%
O0001
(BROTHER HS-70A)
(BROTHER HS WIRE POST - NOT VERIFIED ON A CONTROL - CHECK BEFORE CUTTING)
(WIRE NOT THREADED AT START)
G21 G90
(PUNCH1 - WIRE CONTOUR)
(SIDE PUNCH - KERF IN THE PATH, NO CONTROL OFFSET)
(BEFORE START PUT THE WIRE ON X-20. Y0. - WIRE VERTICAL)
G92 X-20. Y0.
(THREAD THE WIRE AT THE START HOLE)
(LOAD CONDITION 1 AT THE CONTROL)
M00
G40
G1 X-10.165 Y0.
G1 X-10.165 Y-10.165
G1 X10.165 Y-10.165
G1 X10.165 Y10.165
G1 X-10.165 Y10.165
G1 X-10.165 Y0.
G1 X-20. Y0.
(CUT THE WIRE - REMOVE THE SLUG)
M00
M02
%
```

The 0.165 mm offset is the example condition (0.25 mm wire, 0.04 mm gap).

- `G92 X Y` says "the wire stands on this point now". You put the wire
  there before cycle start (jog, edge find or hole centring, wire
  vertical), as the HS-70A operation manual describes for the machining
  start point.
- The program stops (`M00`) to let you thread the wire and load the
  condition, and again to let you cut the wire and remove the slug.
- No `F` word: the condition sets the cutting rate.
- No `G41` / `G42`: the wire offset (wire radius plus spark gap) is
  already in the path. Set the control's offset to zero, or do not call
  an offset register.
- Arcs are `G2` / `G3` with `I J` measured from the arc start.

## Before the first test

1. Open the Machine editor on "Brother HS-70A". Enter the X, Y, U and V
   travels of your machine. The manuals do not give them, so the file has
   none.
2. Replace the example conditions `1` and `2`: set the wire diameter and
   the spark gap of the condition that you will load at the control. The
   path offset is half the wire diameter plus the gap. With the example
   numbers the part size is wrong.
3. Post a 20 x 20 mm square punch (Wire Contour, side Punch, start point
   10 mm outside the square) on a flat scrap plate about 10 mm thick.

## Step 1 - check the program on the control's screen (no motion)

1. Load the file into the control (see the questions below for how).
   The data protection key must be at OFF to load or edit a program.
2. Read the program on the PROGRAM screen. Look for alarms when the
   control reads it. Write down the alarm number and text of each.
3. Turn on machine lock ([M.LCK]) and run the program in MEM mode. The
   axes do not move. Check on the graphic or position screen that:
   - the path is a 20 x 20 square, not 20 x 20 µm and not 1000 times too
     big (decimal point question);
   - the start point is where the program comment says;
   - the program stops at each `M00`;
   - the run ends at `M02` without an alarm.
4. Turn machine lock off.

## Step 2 - dry run with the wire not threaded

1. Raise Z so that the upper nozzle is well clear of the plate.
2. Do not thread the wire. Keep machining power ([ELEC]) and water off.
3. Put the guides on the start point.
4. Run the program in MEM mode with a slow feed (dry run mode or the
   lowest table speed). At each `M00` press [START] again.
5. Watch the guides follow the square. Stop with [HOLD] if a nozzle comes
   near a clamp.

## Step 3 - cut the square in scrap

1. Use a gentle condition from your own condition table (low power).
2. Thread the wire at the start point, wire vertical.
3. Run the program. At the first `M00` load the condition, then press
   [START].
4. After the cut, at the second `M00`, cut the wire and remove the slug.
5. Measure the square. Report the size that you measured and the wire,
   gap and offset that you used.

## Post options to try if the control refuses a word

| Option | Default | Try this when |
|---|---|---|
| Number format | Decimal point (`X12.5`) | The square is 1000 times too small or the control refuses the point: choose Integer um (`X12500`) |
| Start point | `G92 X Y` | The control refuses `G92`: choose Work offset, set the work zero at the control |
| Write G21 / G20 | on | The control refuses `G21` |
| Write the O line | on | The control refuses the `O` line in a file |
| Condition call | `M00` stop and a note | You confirm that `G210 U<n>` calls a stored condition |
| Line ending | LF | The transfer needs CR LF |

## Open questions

Please answer each one in the issue or the PR, with the alarm text if
there is one.

1. Does the HS-70A read a decimal point (`X12.5`), or integer µm (`X12500`)?
2. Does it accept `G21` and `G20`?
3. Does it accept `G92 X Y`? If not, which code sets the start point?
4. Does it accept `%` and an `O` line in a file?
5. Which code calls a stored condition (`G210 U<n>`)? Or do you set
   conditions only on the screen?
6. With AWT: which M code threads the wire (M522?) and which M code cuts
   it?
7. Which code turns taper on, and which word gives the angle? (The post
   refuses taper until this is known.)
8. Does your shop use `G41` / `G42 H<n>` (the control's wire offset)?
9. Does the control accept `M01`? (The post writes `M00` for each stop.)
10. How do programs get to the control (Ethernet, RS-232C, floppy, USB)?
    Which line end, baud rate and parity?
11. What are the X, Y, U, V and Z strokes, and the maximum taper angle?
12. Is the corner chamfer/round function on by default?

When the test is done, report it with the "Machine support report" issue
form.
