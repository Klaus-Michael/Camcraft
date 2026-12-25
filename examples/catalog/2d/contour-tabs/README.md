# Contour with Tabs (2D Contour, lead-in, lead-out, tabs)

A 90 x 50 x 6 mm clean-room plate with four 10 mm corner chamfers. One 2D Contour cuts it out of a 120 x 80 x 6 mm sheet. Four tabs hold the plate in the sheet.

## What it shows

1. **2D Contour (`2D Contour1`, `EM-0600-4FL`):** Cuts the outside of the plate, climb, in three levels: `Z4`, `Z2` and `Z0` (the sheet bottom). The stepdown is 2 mm.
2. **Lead-in:** A 3 mm arc (`lead: { arc: { radius: 3.0 } }`). Each level starts with one `G03` block that ends tangent to the outline.
3. **Lead-out:** A 4 mm line (`links.approach.lead_out`). The levels `Z4` and `Z2` end with one `G01` block before the tool lifts. The level `Z0` has no lead-out: it ends beside a tab, where the levels above left the sheet at its full height, so the tool lifts off the outline there.
4. **Tabs:** Four tabs, 8 mm wide and 2 mm high. The levels `Z4` and `Z2` cut the whole ring. `Z2` is the tab top. The level `Z0` is one pass of four runs: the tool rides over three tabs just above the tab top (`Z2.05`), and the level starts and ends at the fourth tab.

## What to look at

- In `contour-tabs.nc`, each level (`Z4`, `Z2`, `Z0`) has one `G03` lead-in and one lift to the clearance height `Z21`.
- Over each of three tabs, the level `Z0` has a `G01` up to `Z2.05`, 0.05 mm over the tab top, a `G01` along the outline at `Z2.05`, and a `G01` down to `Z0` at the plunge feed. The tool does not retract and does not peck there.
- Over a straight edge, a ridden tab is 14 mm on the tool centre: the tab width plus the tool diameter. The cut on each side stops at a tool radius from the tab, so 8 mm of the tab stays.
- The level `Z0` starts and ends at the fourth tab. That gap is larger than 14 mm: the tab fit keeps room there for two lead moves beside the full 8 mm of the tab.
- The outline corners are `G02` arcs of 3 mm radius: the tool centre rolls around each sharp corner of the plate.
- `build.camscript` sets `lead` with `linear: null`. `add_operation` applies `params` as a merge patch on the seeded linear lead, and a lead holds one shape only (#2876).
- The program cuts to `Z0`, the bottom of the sheet. On a machine, the sheet is on a spoilboard.

## Files

- `model/gen_contour_tabs_obj.py` — generator for the plate: a prism over one octagon, with a watertight check.
- `model/contour-tabs.obj` — generated mesh imported by `build.camscript`.
- `build.camscript` — headless script building `contour-tabs.camproj` and posting `contour-tabs.nc` through CamCraft's undoable commands.
- `contour-tabs.camproj` — committed project with the generated toolpath.
- `contour-tabs.nc` — committed Fanuc NC program verified byte-for-byte in `crates/app/tests/example_catalog.rs`.

## Rebuild and verify

From the repository root:

```sh
cargo xtask catalog --case 2d/contour-tabs
cargo test -p camcraft-app --test example_catalog
```
