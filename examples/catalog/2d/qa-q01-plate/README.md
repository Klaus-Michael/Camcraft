# QA part q01: mounting plate (Face, 2D Pocket, 2D Contour, Drill, 2D Chamfer)

This is the part q01 of the release QA swarm (#2582, brief in `qa/briefs/mill-3axis.md`).
The run of 2026-11-20 made it on v0.24.0 and posted it only after workarounds. It filed
#3019 (the default lead on a contour with tabs was held for crossings), #3020 (a shallow
spot into a 5 mm pilot was refused as a gouge), #3021 (pocket with an island left
scallops, verify passed it) and #3022 (`set_operation_setup` re-sorted operations).
All four are closed. This case runs q01 on main with none of the workarounds: the contour
keeps its default lead and the spot goes into the pilot as it is.

The plate is clean-room, made by `model/gen_qa_q01_plate_obj.py`. It is 120 x 80 x 12 mm,
corners R6, aluminium 6061. A 60 x 40 mm pocket (inner corners R4) is 6 mm deep around a
round island of 16 mm diameter that stands at the plate top. Four 6.6 mm holes go through
on a 100 x 60 mm pattern. One 5.0 mm blind hole, 10 mm deep, is in the island centre
for an M6 x 1 tap. The outside top edge has a 0.5 mm x 45 degree chamfer. The mesh is the
machined envelope, as in the other plates: each drilled hole is 0.2 mm larger in radius.

The machine is the Tormach 770MX. The stock is 126 x 86 x 13 mm: the part box plus 3 mm on each
side and 1 mm on top. G54 is the stock top, front-left corner, so the plate centre is X63 Y43
and the part top is Z-1. All dimensions are in millimetres.

| # | Operation | Tool | Why it is in the part |
|---|---|---|---|
| 1 | Face | EM-1000-4FL, 10 mm end mill | Takes the 1 mm skin to Z-1 (the part top) |
| 2 | Pocket (2D Pocket) | EM-0600-4FL, 6 mm end mill | Two 3 mm levels to Z-7 around the island; the 6 mm tool fits the R4 corners |
| 3 | Outside (2D Contour) | EM-1000-4FL | Outside, through to Z-13, four tabs 3 mm wide and 1 mm high, default lead |
| 4 | Spot (Drill, `spot`) | SPOT-0600: DR-0600 as a 90 degree spot drill | A 2 mm dimple at all five holes, the 5 mm pilot included |
| 5 | Peck drill (Drill, `deep`) | DR-0660, 6.6 mm drill | Four through holes, `G83` with a 4 mm peck |
| 6 | Tap drill (Drill, `drill`) | DR-0500, 5.0 mm drill | The M6 pilot, 10 mm deep from the island top, `G81` |
| 7 | Tap M6 (Drill, `tap`) | TAP-M6, pitch 1.0 | Rigid tap, `G84`, 8 mm deep |
| 8 | Chamfer (2D Chamfer) | CM-0600-90, 90 degree chamfer mill | 0.5 mm x 45 degrees on the outside top edge |

The tools are catalog tools. `SPOT-0600` is the catalog drill `DR-0600` with the kind
`spot_drill` and a 90 degree point (the catalog has no spot drill, #897). The tools have no
modelled holders.

## What to inspect in `qa-q01-plate.nc`

- The post states `G21`. The spindle speeds above the low belt range carry a comment.
- Face: every cut is at Z-1.
- Pocket: the cuts reach Z-7 and none is nearer than 11 mm to the island centre (X63 Y43):
  the island radius 8 and the tool radius 3.
- Outside: the levels are Z-4, Z-7, Z-10, Z-12 (the tab top) and Z-13. The last pass rides over
  the tabs at Z-11.95. The corners are `G2` arcs. The lead is the default one.
- Spot: five `G81` blocks to Z-3. Peck drill: four `G83` blocks, `Q4`, to Z-15.983 (the drill
  point passes 1 mm of break-through below the plate).
- Tap drill: `G81 X63 Y43 Z-11`. Tap: `S600` and `G84 X63 Y43 Z-9 R0 F600`: the feed is the speed
  times the 1 mm pitch.
- Chamfer: one level at Z-1.5, around the plate outline.
- Every rapid below the part top is inside the pocket, over a level that is already cleared.

`2D Pocket` leaves out "a pocket piece at (0, 0) narrower than the tool" (the island hole floor);
this is a note, not a refusal. The through holes and the chamfer cut below the plate and at its edge:
no fixture or spoil board is modelled. Provide clearance below the plate before
adapting this program to a machine. This case has not run on a machine or in a control simulator.

## Rebuild

From the repository root:

```sh
python3 examples/catalog/2d/qa-q01-plate/model/gen_qa_q01_plate_obj.py
cargo xtask catalog --case 2d/qa-q01-plate
cargo xtask catalog --check
cargo test -p camcraft-app --test example_catalog qa_q01
```

The build script imports the mesh, sets the machine, stock and G54, adds the tools and the
operations by commands, picks the pocket floor and the two outline edges by their geometry,
generates all, requires a clean verification, saves the project and posts the program.

## Pinning on every host

The `.nc` is compared byte for byte, like every case. The inputs are exact: the mesh is committed
with six decimals, the positions are whole millimetres, and the program is rounded to three decimals.
The arcs of the R6 corners and the island still pass through the platform math library (#6919 shows
a case whose bytes differ by host). The gate runs on Linux x86_64; this case has not been compared on
macOS or Windows. The test `q01_plate_case_posts_each_operation_for_its_reason` pins the program by
what it must show (levels, cycles, feeds, the island distance), with no value that depends on a last
digit, so a host that moves a digit still sees the byte comparison fail with a named case and the
structural facts stay checkable.
