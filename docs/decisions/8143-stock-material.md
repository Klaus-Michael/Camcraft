## #8143 - Speeds, feeds and suggestions read the setup's stock material

**Decided (owner, 22 Dec).** An operation uses the material in force for its
setup: the setup stock's material, else the document's
(`stock_material::in_force`). An operation offers no material choice of its
own. Every reader of a cutting row, a suggestion, a rating or a power
estimate uses that one function.

**Per-operation speed (owner, 22 Dec).** A tool has cutting rows for
different materials. Each operation takes its spindle speed from the tool's
row for the material in force for its setup (`cutting_rows::rpm_in`: the row
naming it, else the `Unknown` row, which is the tool's own `rpm`), unless the
operation states its own speed. Nothing on the tool entity moves when a
material is stated. The one answer is read at the post (`posting::posted_rpm_in`:
the S word, the machine's spindle checks, the belt range, the workholding
limit, the setup sheet), and at generation (`tool_gate::job_tool` hands the
generator a tool with that speed), so S and a feed computed from S cannot
disagree: a tap's F is the pitch times the operation's own S. The stamp of a
tap digests that speed.

**Dropped.** First design: seed the tool's running rpm from the material that
its operations share, and refuse a tool whose operations differ
(`shared_tool_rows`). One shared speed was the wrong model for a tool with a
row per material; the owner replaced it. The gate kind is removed.

**One row, written and shown.** Apply suggestion writes the speed and the feed
together into the row in force for the operation's setup (the row naming the
material, else the `Unknown` row, stored on the way): `cutting_rows::with_row_speed`.
The Feeds tab shows the speed that posts and names its source ("from the Mild
steel row"); typing in its Spindle speed field writes that same row, so the
edit changes what posts. The operation's own spindle speed is still the way
to run one operation apart from the row. A raised running feed on the tool
still does not raise a row's rating (#2724).

**Stamp and chip load (no conditional skip).** The stamp digests the speed
that posts for every operation that spins the spindle on a tool that has
cutting rows, always, not only where it differs from the tool's own speed
(`stamp_tool`): a saved project whose operations use such a tool reads out of
date once and regenerates. A tool with no rows posts its own speed, which no
stamp read before; stamping it would make every saved project stale (the
#6548 and #7117 precedent says to scope a stamp term), and the chip check
below judges the pair of such a tool all the same. This is the one scope
choice against "digest every spinning operation". The pair check (next paragraph)
judges the posted S and F pair of every operation of a judged kind, every
time, whether or not the tool has rows.

**What is judged, per kind.** Judged: end, ball, bull and taper cutters (feed
per tooth against the table's window; on a side pass raised by the radial chip
thinning that the engagement allows, on a plunge, ramp or helix not raised) and twist, spot and center drills (feed per revolution
against the drill table's top, which is `drill_data::FEED_CEILING_SHARE` (2.0)
times its start: the table states a start at or under the middle of a range,
not a window). Not judged, with the reason: a tap (its feed is the pitch
times the speed by construction; generation reads the same speed and the stamp
digests it); a reamer, a bore or counterbore, a thread mill, a T-slot,
keyseat, dovetail, lollipop, form or form-mill cutter and the turning tools
(no cutting-data table speaks for them; `feed_rating` judges a reamer or
thread mill against its own row, #2598); a tool that states no tool material,
or a mill that states no flutes (the unstated-limit law). These ops are
not judged, never judged as fine.

**The feed judged is the feed posted.** `chip_pair::feeds::posted` states, for
each kind, every number that its generator writes as F on a move that cuts. It
has no wildcard arm, so a new kind does not compile without its feeds. The
check judges each of them and names the worst by its row on the page ("plunge
feed 630 at 300 rpm"). "Pass" allows chip thinning. "Full" does not: the tool
can stand in material at its full width. A Full feed (and an entry feed that a
job does not need) counts only where a move of the generated path runs at it;
an operation with no path yet is judged on all of them.

| Kind | Posted feeds (F) | Judged as | Path read by |
|---|---|---|---|
| Drill (all cycles but taps; twist, spot, center drill, chamfer mill) | `plunge_feed` only. `feed` is not posted | per revolution (drills) or per tooth (chamfer mill), Full | `posted_feed` (the F word), shipped projects |
| Drill, tapping cycles | pitch x speed | not judged: right by construction | `tap_cycle_7453` |
| 2D Pocket, 2D Adaptive, Slot, Circular, Bore, 3D Pocket, Rotary Offset | `feed`; `plunge_feed`; `approach.plunge_feed` where stated; ramp, helix and arc entry (`Approach::descent_feed`: `ramp_feed`, else `feed`); lead-in (`Approach::lead_feed`) | `feed` Pass, the others Full | shipped projects; 2D Pocket also by the F word (`posted_feed`) |
| 2D Offset | as above | as above | `setup_align_2d_kinds` |
| Multi-Axis Rough | as above | as above | `setup_align_multiaxis` |
| 2D Contour | as above, and `finish_feed` where the finish sequence is on | `finish_feed` Pass | shipped projects |
| 3D Finish | `feed`; `plunge_feed`; `boundary_feed` where the boundary pass is on | `boundary_feed` Pass | shipped projects |
| Face, Trace, Engrave, 2D Chamfer, Deburr, Trochoidal slot, 5-Axis Contour, 5-Axis Flow, Swarf, Rotary Contour, Rotary Parallel, Rotary Guided | `feed`; `plunge_feed` | Pass; Full | shipped projects |
| 5-Axis Parallel, Advanced Swarf, Multi-Axis Contour, Rotary Flow | `feed`; `plunge_feed` | Pass; Full | `setup_align_multiaxis` |
| V-Carve | `feed`; `plunge_feed` | Pass; Full | `v_carve_op` |
| Multi-Axis Deburr | `feed`; `plunge_feed` | Pass; Full | `mcp_multiaxis_deburr` |
| Thread | `feed` scaled to the tool centre; `plunge_feed` | not judged: no chip table for a thread mill (`feed_rating`, #2598) | - |
| Slot Undercut | `feed`; `plunge_feed` | not judged: no chip table for its cutters | - |
| Turning kinds (12) | `feed`; `plunge_feed` | not judged: feed per revolution of the work | - |
| Probe, plasma, waterjet, laser, wire, sinker, center punch | no chip | not judged | - |

Every row is pinned by `every_kind_has_a_row_and_each_of_its_posted_feeds_is_judged`:
each feed in turn is over the table and must be named. "Path read by" names
the suite that reads the generated moves with `feeds::unlisted` and fails on a
number that the table does not know. A ladder can run a pass slower than its
feed (a corner, a thin wall, the engagement limit, the feed modulation), never
faster; the check reads the stated feed.

Not judged, because the move cuts nothing: the return feed of a trochoidal
path (over its own cut floor) and the retract feed (straight up).

Choice: a plunge feed is judged as a cut in every milling kind, also where one
job plunges beside the stock. The parameters do not say which plunge is in
air, and several entries fall back to a plunge into material. The safe side is
the refusal; a lower plunge feed clears it. Dropped: a warning only for a
plunge (a plunge into solid at many times the table would post).

An adaptive feed that is raised for a thin chip (`Apply suggestion` at a small
optimal load) also runs the ramp or helix entry, at the full width, while no
ramp feed is stated. Under an optimal load of about 17% of the diameter such an
operation can read Review. The entry's own ramp feed clears it.

**Spindle hold on a row.** `ChangeTool` held only the tool's own speed to the
machine's maximum. A row that is in force (on the active setup, or on the
setup of an operation of the tool) is what posts, so it is held to that
setup's machine too, with a note that names the row. A row in force nowhere
stays as typed; the post judges it when it comes in force. The chip refusal of
a held edit reads each operation at its own row's speed.

**Drills, in plain words.** For a drill the limit is the table's top, which is
twice its start, and a refusal is above twice that limit: four times the
start. A warning runs from the top of the range to twice the top. Numbers
from the read (feed per revolution, HSS): a 3 mm drill in mild steel has a
start of 0.040, a limit of 0.080, posts with a warning up to 0.156 and is
refused from 0.164; a 6.8 mm drill has a start of 0.0767, a limit of 0.153, a
warning up to 0.299 and a refusal from 0.3145. The owner's rule ("refuse above
2 x the table's limit") is kept as decided; a drill stands wider than a
mill because its limit is the top of its range.

**Seen before the post.** The pair is a warning of the operation: up to
twice the limit the operation reads Review, above it reads Post refused, the
moment it is generated, and the Issues card shows a row that names it ("Chip
load x1.50 of the Mild steel table for T3"). A pair up to twice the limit is
also listed in the post result (`PostWarningKind::ChipLoad`). The program gate
refuses the post above twice the limit, with or without a machine. A
per-operation file (and each mount's file) carries only the warnings of its own
operations. The Issues row of a Stale, Incomplete, Review or Post refused
operation all end with the same chip line; the Incomplete arm uses the same
helper and is not pinned (no fixture makes an operation Incomplete here). The
judgement costs nothing on a still frame: it is made once on a hold-cache miss,
keyed by the edit revision, and the rows read the phrase from the cache
(`PostHoldCache::chip_phrase`, #2201).

**Block or warn (owner decision, 22 Dec).** The pair check is its own clause of
the program gate (`ChipLoad`), so it runs for every post, with or without a
machine. A pair above `chip_pair::BLOCK_FACTOR` (2.0) x the table's limit
refuses the post by name; a pair between 1 x and 2 x the limit reads Review (a
warning that names the factor, kind `chip_load`) and the post goes on. A fleet
council on coor (id gh-6771450.1) was left unsettled after 3 rounds, with 1
agree for the owner's option and no objection, so the owner decision stands;
if it settles differently the constant changes. Shipped catalog tools at their own untouched numbers (Face, 2D Pocket
and 2D Contour at the kind's seed feed 1200) exceed the table, as the sweep
`list_the_shipped_milling_tools_that_exceed_the_chip_table` prints (a tool
that states a tool material and flutes; the shipped drills state no tool
material, so a drill is not judged). The factor is the feed per tooth over the
table's limit; a tool with a factor above 2.0 is refused, the rest warn:

```
Aluminium6061: 11 tools over the table at the kind's seed feed (33 of 69 tool-and-operation pairs)
  EM-0200-2FL: 0.0333 mm/tooth at 18000 rpm, table 0.0167 (x1.99)
  EM-0300-2FL: 0.0400 mm/tooth at 15000 rpm, table 0.0250 (x1.60)
  EM-0400-2FL: 0.0500 mm/tooth at 12000 rpm, table 0.0333 (x1.50)
  EM-1200-2FL: 0.1250 mm/tooth at 4800 rpm, table 0.1000 (x1.25)
  Router up-cut 3 mm: 0.0333 mm/tooth at 18000 rpm, table 0.0250 (x1.33)
  Router down-cut 3 mm: 0.0333 mm/tooth at 18000 rpm, table 0.0250 (x1.33)
  Router compression 3 mm: 0.0333 mm/tooth at 18000 rpm, table 0.0250 (x1.33)
  Router up-cut 1/8 in: 0.0333 mm/tooth at 18000 rpm, table 0.0265 (x1.26)
  Router down-cut 1/8 in: 0.0333 mm/tooth at 18000 rpm, table 0.0265 (x1.26)
  Router compression 1/8 in: 0.0333 mm/tooth at 18000 rpm, table 0.0265 (x1.26)
  BB-0600-R1: 0.0632 mm/tooth at 9500 rpm, table 0.0500 (x1.26)
MildSteel: 12 tools over the table at the kind's seed feed (36 of 69 tool-and-operation pairs)
  EM-0200-2FL: 0.0333 mm/tooth at 18000 rpm, table 0.0133 (x2.50)
  EM-0300-2FL: 0.0400 mm/tooth at 15000 rpm, table 0.0200 (x2.00)
  EM-0400-2FL: 0.0500 mm/tooth at 12000 rpm, table 0.0267 (x1.87)
  EM-1200-2FL: 0.1250 mm/tooth at 4800 rpm, table 0.0800 (x1.56)
  Router up-cut 3 mm: 0.0333 mm/tooth at 18000 rpm, table 0.0200 (x1.67)
  Router down-cut 3 mm: 0.0333 mm/tooth at 18000 rpm, table 0.0200 (x1.67)
  Router compression 3 mm: 0.0333 mm/tooth at 18000 rpm, table 0.0200 (x1.67)
  Router up-cut 1/8 in: 0.0333 mm/tooth at 18000 rpm, table 0.0212 (x1.57)
  Router down-cut 1/8 in: 0.0333 mm/tooth at 18000 rpm, table 0.0212 (x1.57)
  Router compression 1/8 in: 0.0333 mm/tooth at 18000 rpm, table 0.0212 (x1.57)
  BB-0600-R1: 0.0632 mm/tooth at 9500 rpm, table 0.0400 (x1.58)
  BB-1000-R1: 0.0923 mm/tooth at 6500 rpm, table 0.0800 (x1.15)
Stainless304: 19 tools over the table at the kind's seed feed (57 of 69 tool-and-operation pairs)
  EM-0200-2FL: 0.0333 mm/tooth at 18000 rpm, table 0.0100 (x3.33)
  EM-0300-2FL: 0.0400 mm/tooth at 15000 rpm, table 0.0150 (x2.67)
  EM-0400-2FL: 0.0500 mm/tooth at 12000 rpm, table 0.0200 (x2.50)
  EM-0600-4FL: 0.0316 mm/tooth at 9500 rpm, table 0.0300 (x1.05)
  EM-1200-2FL: 0.1250 mm/tooth at 4800 rpm, table 0.0600 (x2.08)
  Router up-cut 3 mm: 0.0333 mm/tooth at 18000 rpm, table 0.0150 (x2.22)
  Router down-cut 3 mm: 0.0333 mm/tooth at 18000 rpm, table 0.0150 (x2.22)
  Router compression 3 mm: 0.0333 mm/tooth at 18000 rpm, table 0.0150 (x2.22)
  Router up-cut 6 mm: 0.0333 mm/tooth at 18000 rpm, table 0.0300 (x1.11)
  Router down-cut 6 mm: 0.0333 mm/tooth at 18000 rpm, table 0.0300 (x1.11)
  Router compression 6 mm: 0.0333 mm/tooth at 18000 rpm, table 0.0300 (x1.11)
  Router up-cut 1/8 in: 0.0333 mm/tooth at 18000 rpm, table 0.0159 (x2.09)
  Router down-cut 1/8 in: 0.0333 mm/tooth at 18000 rpm, table 0.0159 (x2.09)
  Router compression 1/8 in: 0.0333 mm/tooth at 18000 rpm, table 0.0159 (x2.09)
  Router up-cut 1/4 in: 0.0333 mm/tooth at 18000 rpm, table 0.0326 (x1.02)
  Router down-cut 1/4 in: 0.0333 mm/tooth at 18000 rpm, table 0.0326 (x1.02)
  Router compression 1/4 in: 0.0333 mm/tooth at 18000 rpm, table 0.0326 (x1.02)
  BB-0600-R1: 0.0632 mm/tooth at 9500 rpm, table 0.0300 (x2.11)
  BB-1000-R1: 0.0923 mm/tooth at 6500 rpm, table 0.0600 (x1.54)
```

The faced_doc pins of `cutting_data.rs` keep the shipped 2-flute tool, its tool
material and its numbers: in aluminium it is x1.5 over the table, so it posts
with a warning. A refusal names where the speed comes
from: "the tool's own speed", "the tool's Unknown row" or "the <material> row".

**Row writes.** A stored `Unknown` row is the row in force for a material that
no row names: a speed written there changes that row alone and leaves the
tool's own numbers (the document's seed) and the row's own feed.

**Typed feeds stay.** #890 and #2015 asked that an operation on a stock of
material X post X's row and that old files load unchanged. They did not ask to
overwrite a number the user typed; that was an implementation choice. A
material change now re-seeds a feed, stepdown or stepover only while it is
still the previous row's number or the kind's own seed
(`cutting_rows::reseeded_params`). A typed number stays; undo still restores
exactly. The existing fixtures that made an operation with explicit numbers
now start from the `Unknown` row's numbers.

**Test changed (item 5).** `cutting_unknown_row.rs` said "the tool's spindle
follows the document's material, not a stock's". That was the #2015 rule
(a tool is shared, so only the document may move it). It is the bug of this
issue: with the steel stock the spindle ran the Unknown row (6600 rpm instead
of 1500 rpm for the drill of the issue). The test now says each operation runs the
speed of the tool's row for the material in force on its setup.

**Operation page.** The "Workpiece material" combo queued `SetWorkMaterial`
(the document). It is now a read-only line ("Mild steel (stock of Setup1)")
and an "Open Stock page" button. `SetWorkMaterial` stays at the document
level (MCP `set_work_material`, the project file).

**Old projects.** Nothing seeds on load and no stored number moves. The
posted S of an operation changes only where its tool has a row for the
material in force that differs from the tool's own speed (it used to run the
tool's own). The toolpath depends on the speed only for a tap, so the tap's
stamp digests the setup's row speed (`stamp_tool`, `Tap` arm): a saved tap
whose row speed differs reads out of date once and regenerates. For a tool
without such a row the bytes are unchanged, so `GENERATOR_OUTPUT_VERSION`
stays. The post is read live, so a changed S needs no stamp.

### Audit: every reader of the material

| Reader | Read before | Now | Note |
|---|---|---|---|
| `cutting::suggest` (milling, drill via `cutting_hole`, taps refused, turning via `cutting_turn`) | document | `in_force(op.setup)` | wrong, fixed |
| `cutting_rows::row_of` | document | `in_force(active setup)` | wrong, fixed (no caller outside tests) |
| `cutting_rows::seed_feed_for_tool`, `retargeted_params` (new op, retarget) | `in_force` | same | already right |
| the S word: `posted_rpm_for` (post, machine spindle checks, belt range, workholding limit, setup sheet) | `tool.rpm` | `posted_rpm_in`: the row for `in_force(op.setup)` | wrong, fixed |
| generation of a tap (F = pitch x S) and its stamp | `tool.rpm` | the same row speed | wrong, fixed |
| `ApplyCuttingData` (speed now, where it writes) | `tool.rpm` | the row in force | wrong, fixed |
| `SetStockMaterial` ops (which ops follow a stock) | the setup's name | the stock entity's name | fixed |
| `AddTool`, `ChangeTool`, `SetWorkMaterial` tool seed, `operation::feed_rating` | document | document | kept: the tool's own numbers are the default row's and the running feed (#2724) follows the document |
| `machine::check_document` power estimate | document | `in_force(op.setup)` | wrong, fixed |
| `ChangeTool` chip-load refusal (`tool_hold`) | document | `in_force(op.setup)` for each op | wrong, fixed |
| UI guided tool copy (`state_guided_tool*`) | document | `in_force(active)` | wrong, fixed (AddTool seeds that) |
| UI operation page "Workpiece material" | document, writable | read only, from `in_force` | wrong, fixed |
| `sheet_report::stock_of` | stock else document | `in_force` | already right, one function now |
| `cut_recipe`, `waterjet_recipe` (waterjet, plasma, laser recipes), `commands/operation/recipe.rs`, `edit_links` | `in_force` | same | already right (pins in `cut_recipe` tests) |
| `agie_inspection`, `agie_profile` (EDM) | `in_force` | same | already right |
| `commands/cutting_data.rs` `ApplyCuttingData` (via `suggest`), `SetWorkMaterial` ops | per-setup | same | already right |
| `mcp` `set_work_material`, `get_job.work_material` | document | same, and `get_job` lists `material_in_force` for each setup | document level on purpose: the document's own value |
| `project/wire.rs` save, `document_copy` census, `schema` | document | same | the document's stored field, not a read for cutting |
| `operation::material*`, `frame`, `area`, `probe` ... `material_of` | - | - | name clash: the uncut stock body, not the workpiece material |

Operation kinds and their path: milling kinds with a feed (`cutting::feed_mut`:
face, contour, pockets, slot, 3D, 5-axis, swarf, bore, thread ...) use
`suggest` tabulated rows (end mill, ball, bull, taper); Drill and taps use
`cutting_hole` (taps are refused by name); Turning and Facing and Grooving
(CSS ops) use `cutting_turn`; Waterjet, Plasma and Laser use `cut_recipe` /
`waterjet_recipe`; Wire EDM and Agie use `agie_*`. Wire, probe and the others
that mount no tool state no material read.

Pins: `stock_material_in_force.rs` (drill: tool untouched, S 6600 -> 1500, undo restores the whole tool and operation; own speed kept through steel, aluminium, steel and undo; one tool in two setups posts each setup's row; end mill pocket; turning; power check; retarget) and `tap_cycle_7453.rs` (a tap's F is the pitch x the steel row's speed, and the stamp goes stale). The changed `cutting_unknown_row.rs` pin reads the operation's speed. Recipe and EDM paths were already right (existing `cut_recipe` pins). No fixture shares one stock between two setups, so that key is not pinned; it reads the stock entity's name.
