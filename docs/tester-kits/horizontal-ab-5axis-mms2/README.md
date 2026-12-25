# Horizontal A/B 5-axis air-cut kit (Milling Machine Simulator 2)

**Machine:** `assets/machines/horizontal-ab-5axis-g550style.mch` - a horizontal spindle (Z), the table on a swivel arm (A, about X, -45 to +225 deg) and a rotary table on the arm (B, endless). It matches the Five-axis CNC mill of the game Milling Machine Simulator 2. Millimetres.
**Tests:** issue #7522. The user guide is `docs/user-guide/milling-machine-simulator-2.md`: read it before you run a program.
**Built by CamCraft:** `crates/post/tests/script_rotary/horizontal_ab_kit.rs` makes each stream, posts it with `fanuc.cps` (post option `toolOffsetWords: mounted`) on the machine file, and compares the result with the program in this folder. The test reads each program back with a model of the machine (the tip in the work frame, `G43.4`, the five axes in a straight line in each block). A tool body of 10 mm diameter and 80 mm length stays at least 4.9 mm clear of a 100 mm test cube at each block end and at 15 points inside each block.

All programs are air only. The tip never comes nearer than 10 mm to the faces of the test cube.

## The test cube and the work offset

- A cube of 100 mm on the B table, centred on the B axis.
- **G54 at A0 B0: X0 Y0 Z0 on the centre of the cube's top face.** At A0 B0 the table faces up (+Y), the spindle is along Z.
- Tool: any tool of up to 10 mm diameter and 80 mm length.

## The programs

| File | What it does | What you check |
|---|---|---|
| `indexed_faces.nc` | 3+2. At A0: a square 10 mm off each side, at B0, B90, B180 and B270 (B goes on to 270, it does not turn back). Then at A90 (table face to the spindle): a square 10 mm over the top face at B0, B90, B180 and B-90, one operation each. | The four squares on the top face lie on the same place of the cube. If they turn with B, the control does not hold the tip in the table frame. |
| `tcp_cone.nc` | Continuous 5-axis. The tip stays at one point 20 mm over the top-face centre while B turns a full turn (0 to 360) and A swings between 50 and 70. Then a flowline: the tip moves along X at 20 mm while B turns from -30 to +30. | The tip must not move during the cone. B must climb to 360 and must not turn back at 180. |

Between operations the post lifts Z with `G91 G28 Z0` and turns A and B back to zero. After the sides (B at 270), this turns B back by 270 deg at the lifted Z. Watch it.

## What is not known

The values in the machine file that are marked EXAMPLE, and the open questions of #7522: the +A and +B directions, the A axis line and the B centre, the rates, the tool change position, and whether the control accepts an H or a D word. Tell us on the issue what you see.
