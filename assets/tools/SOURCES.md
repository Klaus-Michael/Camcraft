# Sources of the starter catalog numbers

This file records where the cutting numbers of `catalog.json` come from.
The catalog reader does not read this file. A test in
`crates/tools/src/catalog_asset_tests.rs` pins the rule of each section.

## Drills (`DR-` and `DRJ-` rows), feed per revolution (#7200)

Source: Norseman Drill & Tool, "Feeds & Speeds For Drills", public web
page `www.norsemandrill.com/feeds-speeds-drill.php` (read as a printout,
pages 2-3 of 5). The page gives a general rule for twist drills: the feed
per revolution is 0.001 in for each 1/16 in of drill diameter, plus or
minus 0.001 in on the total.

In metric units the rule is `0.016 x D` mm/rev (D in mm), and the band is
`0.016 x D - 0.0254` to `0.016 x D + 0.0254` mm/rev.

Each drill row states a feed of `(0.016 x D - 0.0127) x rpm` mm/min,
rounded down to 5 mm/min. That is between the rule and the low end of its
band: a drill cuts a chip and does not rub, and the stated feed stays at
the low side. The test pins each row between `0.016 x D - 0.0254` and
`0.016 x D` mm/rev.

The rpm of each row did not change. The rows state no tool material, and
their surface speeds (about 310-465 SFM) are above the same page's
200-300 SFM for high-speed-steel drills in aluminium. Lower the rpm for a
high-speed-steel drill; the feed per revolution stays the same.

## Jobber drills (`DRJ-` rows), length outside the holder (#8504)

Source: DIN 338, the full length and the flute length of a jobber drill
for each diameter. The flute length of a row is that of the standard.

`shank_len` is the plain shank between the flutes and the holder. It is
not the whole free shank of the drill: a part of the shank is in the chuck
or the collet. Each row takes this clamped length off the full length:

| Diameter | Clamped length |
|---|---|
| 2 to 4.2 mm | 20 mm |
| 5 to 6.8 mm | 25 mm |
| 8 to 12 mm | 30 mm |

Thus `shank_len = full length - flute length - clamped length`. Example:
an 8 mm drill is 117 mm long with 75 mm of flutes. 30 mm is in the holder,
12 mm of shank is free, and the holder starts 87 mm above the tip.

The clamped lengths are our choice for a usual chuck or collet, not a
value of the standard. A drill that is held shorter or deeper needs its
measured length in the tool. The test pins a clamped length of 20 to 30 mm
for each row.

## Drills (`DR-` rows) and taps (`TAP-` rows), clamping depth (#8507)

The length outside the holder is `flute_len + shank_len`. Each row keeps
`shank_len > 0` (the flute length of the row stays out of the holder) and
leaves at least `18 mm` and `30%` of the standard overall length clamped
inside the holder.

The standard lengths are a comparison only. The flute length of a `DR-` row
is `3 × D`, and a real DIN 338 drill has longer flutes: at the length
outside of a `DR-` row, the holder can grip its flutes. For a DIN 338 drill,
use the `DRJ-` row of its diameter, or enter the measured lengths.

- **`DR-` rows** compared against **DIN 338** jobber-series overall lengths
  (published DIN 338 metric table, e.g. Alpen / standard tooling charts):
  2.0→49, 2.5→57, 3.0→61, 3.3→65, 3.4→70, 4.0→75, 4.2→75, 4.5→80, 5.0→86,
  5.5→93, 6.0→93, 6.6→101, 6.8→109, 8.0→117, 8.5→117, 9.0→125, 10.0→133,
  10.2→133, 11.0→142, 12.0→151, 13.5→160 mm.
  Rows `DR-0200` through `DR-0340` are shortened from the placeholder
  `shank_len: 40.0` to `25.0`, `29.5`, `31.0`, `33.0`, and `36.0` mm so they
  leave 18–24 mm (34–37% of DIN 338 overall length) in the holder. Their
  `3 × D` flute lengths (on a 0.5 mm step) are unchanged.
- **`TAP-` rows** compared against **DIN 371** (M3–M10, reinforced shank)
  and **DIN 376** (M12, reduced shank) overall lengths:
  M3→56, M4→63, M5→70, M6→80, M8→90, M10→100, M12→110 mm.
  Rows `TAP-M3`, `TAP-M4`, `TAP-M5`, `TAP-M6`, `TAP-M8`, and `TAP-M12` set
  `shank_len` to `26.0`, `23.0`, `30.0`, `35.0`, `41.0`, and `49.0` mm so every
  tap leaves at least 19 mm and at least 30% of overall length in the holder.

## Integral keyless drill chucks

The dimension tables for the integral keyless drill chuck profiles, the
SF32 spindle mount and their sources are in
`docs/decisions/8734-keyless-drill-chucks-and-sf32.md`.
The chuck sizes come from public manufacturer catalogues, with closed jaws,
and are design allowances for a generic holder. The SF32 mount comes from the
machine owner's spindle drawing. Check the actual holder before machining.
