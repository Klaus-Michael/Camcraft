## #8734 - Keyless drill chucks on steep tapers, and SF32 holders

**What was decided.** The built-in holder library gets two new groups of
entries. A user can pick them by name in the same lists as the other holders.
Nothing that exists is changed: no tool, machine, project default or page.

1. A keyless drill chuck, in three sizes, on each of ten steep tapers (BT30,
   BT40, BT50, CAT30, CAT40, CAT50, SK30, SK40, SK50, ISO30). The entry is
   named `<taper> Keyless drill chuck <min>-<max> mm`.
2. A new spindle mount, SF32, with its own connection code. It has 24
   entries: ER16, ER20, ER25, the Weldon and shrink-fit bores of SK30, and the
   three chuck sizes. SF32 is never mapped to SK30 or BT30: the connection
   checks keep it apart.

| Chuck | Shank range (mm) | Nose OD (mm) | Sleeve OD (mm) | Gauge length (mm) |
|---|---:|---:|---:|---:|
| small | 0.3-8 | 38 | 40 | 111 |
| medium | 1-13 | 50 | 52 | 132 |
| large | 1-16 | 58 | 60 | 130 |

The jaws take any round shank of their range, not only fixed sizes (a new
connection code `DRILL CHUCK min..max`, a continuous range). A shank outside
the range is refused by name when the chuck is picked, when the tool's shank is
edited later, and when a component stack joins a tool to the chuck.

**Sources (public manufacturer documents, closed jaws, mm).** Each row is
the chuck body OD and the length L from the gauge line to the nose.

| Chuck model | Range | OD | L |
|---|---:|---:|---:|
| [Parfaite BT-KUP](https://parfaite.com/en/product/bt-keyless-drill-chuck/), BT30 KUP08-080 | 0.3-8 | 38 | 80 |
| Parfaite BT40 KUP13-100 / KUP13-130 | 1-13 | 50 | 100 / 130 |
| Parfaite BT40 KUP16-130 | 3-16 | 58 | 130 |
| [Showa general catalog, p. 107](https://www.showatool.com/english/company/pdf/showa_tool_general_catalog-2.bt.pdf#page=72), BT30 / BT40 SDC08-080 | 0.5-8 | 37.5 | 90.5 |
| Showa BT50 SDC08-100 | 0.5-8 | 37.5 | 110.5 |
| Showa BT30 / BT40 SDC13-100 | 1-13 | 50 | 111.5 |
| Showa BT50 SDC13, order code 13293 | 1-13 | 50 | 131.5 |
| [Bilz CNC Tool Holders, NC Drill Chuck](https://www.bilz.de/fileadmin/user_upload/Bilz_Ostfildern__D-E_/Download/kataloge/Deutsch___Englisch/4_Bilz_CNC_Tool_Holders_202407.pdf#page=17), WNDC/1-16-88/BT40 | 1-16 | 50 | 100 |
| Bilz WNDC/1-16-99/BT50 | 1-16 | 50 | 111 |

**Generic envelope (design allowance, not a model).** The nose OD of each size
is the largest listed body OD of its capacity (38, 50, 58). The default gauge
length is the longest listed L of the group, rounded up to whole mm (111, 132,
130), so the drawn steel is never shorter than a real model. The outline keeps
the full OD over the first 8 mm (the jaws) and 2 mm more in diameter at the
sleeve. The back covers the larger of the sleeve and the flange of the taper. It
starts at least 6 mm before the flange and no farther than 54 mm from the nose
(capacity up to 8 mm) or 70 mm (larger capacities); these limits come before the
shortest listed nose-to-flange spans, so a shorter model is also covered. The
tool's projection is measured to the closed jaws. The flange and standoff come
from the selected taper. A real chuck can differ: check its range, gauge length
and outline before use. An extended model (for example a BT50 KUP13-180)
needs its own length.

**SF32.** Gauge diameter 30.8 mm at the spindle face, cone half angle
7.5725 degrees. The exposed part of the cone has the radius
`15.4 + s * tan(7.5725 degrees)` for a standoff `s`. The drawing's section
inside the spindle (cone to about Z-42.9, a relief to 20.6 mm, a drawbar stub to
18 mm, 55.8 mm overall) lies above the gauge line and never adds to stick-out,
gauge length or the collision bands. The drawing gives no outside flange or body,
so the entries use the SK30 flange (50 mm, 15.9 mm thick, 3.2 mm standoff) and
the SK30 bodies and gauge lengths. These envelopes make no claim about a
particular shop holder. The ER range stops at ER25 (no ER32). The SF32 numbers
come from the machine owner's own spindle drawing, not from a public standard.

**Why.** A drill chuck is the usual way to hold a drill on a mill, and the library
had no entry for it on a steep taper. A user could only draw a holder by hand. The
SF32 mount of a small Swiss-built mill had no holder at all.

**Alternatives dropped.** Mapping SF32 to SK30 or BT30 would accept the wrong
spindle connection and apply the 7/24 slope. A chuck with fixed sizes only
(like a collet) would refuse a drill that a real chuck holds.

**Side-load warning.** Jaws hold a tool along its axis and do not hold side
load. A chuck on a tool that cuts sideways (an end mill, a face mill, a chamfer
mill, a ball or bull nose, a thread mill, a slot or form cutter, a boring bar)
gives the warning "a drill chuck does not hold side load" at five places: in the
holder picker note, on the operation (the hold count of Review and Issues), in
the Review list (kind `drill_chuck`), in the setup sheet (a `REVIEW` line) and in
the post check (a warning of the posted file). It only warns; it never blocks
the post. A drill, a spot drill, a center drill, a reamer, a counterbore and a tap
get no warning. A tap is counted as axial because the chuck is loaded along the
axis; its torque grip is not judged (a rigid-tapping holder is a different
holder).

**Not in this change (they belong to page or default changes).** Quick buttons
and a size selector in the tool editor and the holder form; the machine file of
the Picomax 55 naming SF32 as its mount and proposing SF32 ER20; the catalog
edit of the 21 `DR-` drills and the withdrawal of the `DRJ-` rows. The jobber grip
and reach of the `DRJ-` rows is already on main (#8504).

**Compatibility and future cost.** The library is a table in code: no project key
is added. A project that names a chuck or SF32 holder opens in this version and
later ones. An older version refuses an unknown SF32 mount, library entry or
component connection at load, by name. Keep the names stable. Replacing an
envelope with measured dimensions needs a distinct entry or a migration, and
fresh clearance checks.
