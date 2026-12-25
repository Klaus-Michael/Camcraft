# Wrapped A axis on the right side, in inch: a ring groove

This original example is step 3 of the staged microARC 4 kit
(`docs/tester-kits/tormach-770mx-microarc4-staged/`, issue #7109).
It is a continuous 4-axis program for a microARC 4 on the **right side** of a Tormach 770MX, posted in inch.

The model is a 3/4" (19.05 mm) round bar, 1" (25.4 mm) long, along X.
The free end face is at X0 and the bar runs to +X, toward the chuck.
A round-bottom ring groove wraps once around the bar at X12.7 (1/2" from the free end).
The groove profile is an arc of radius 5 mm, and the groove is 1.5 mm (0.059") deep at its centre.
The generator `model/gen_wrap_right_inch_obj.py` checks that the mesh is closed and that each facet faces out.

The built-in machine `Tormach 770MX + microARC 4 (right side)` supplies the A axis along X, with the axis vector reversed.
The setup `Wrap` posts with the `Tormach PathPilot` post, and the WCS origin is on the rotary pivot.
The stock is the real bar: 3/4" across and 2" long, from X0 into the chuck.
It goes on 1" past the model, more than one tool diameter, so the operation leaves the chuck-side end face alone and the tool stops at X1.0.
The script sets the document unit to inch last: the numbers in the script are mm, and the program is `G20`.

| Order | Operation | Kind | Tool | What it does |
| --- | --- | --- | --- | --- |
| 1 | Ring groove | Rotary Parallel | `BN-0600` (6 mm ball, 15 mm flutes, no holder) | Passes along X with a 3 mm stepover round the bar; each pass rides the skin, dips into the groove, and runs over the free end face down to the centreline |

What to inspect in `wrap-right-inch.nc`:

- `G20` on line 2, and `G53 G0 Z0` before the first `G0 A..`.
- The moves that turn A together with X, Y or Z are `G93` (inverse time, F = 1 / minutes). `G94` comes back before each other feed.
- A counts on through the whole turn (from A88.477 to A-267.978), with no jump back through 0.
- The lowest Z in the groove is 0.3156" (the groove floor radius, 0.375 - 0.059, as sampled). The highest X is 1.0: the tool does not pass the end of the model toward the chuck.
- The program ends at A-261.352 with Z at the top. The next program's first `G0 A..` unwinds A.

The recorded run time is about 11.9 minutes at 31.5 ipm.
