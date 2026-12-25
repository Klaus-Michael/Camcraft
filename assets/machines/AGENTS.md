# AGENTS.md — how to write a `.mch` machine definition

Companion to the root AGENTS.md and to `assets/posts/AGENTS.md` (the
post side of the same contract). Provenance: original JSON, authored
from public machine-tool spec sheets, RS-274/ISO 6983 axis-lettering
convention, and machine-tool handbooks — for CAPABILITY NUMBERS and
behavior only. No vendor definition file was read, adapted, or
paraphrased; the layout was specced from Autodesk's published
post-processor documentation (behavior only) — the grammar and every
key name are ours (`crates/app/src/machine.rs`, `post/machine.rs`).

## What a `.mch` is

Plain JSON, parsed twice on purpose. The CHECKER (`crates/app/src/machine.rs`)
reads the file form for limits and collision (travel bands, spindle
envelopes, toolchanger counts, traverse timing); the POST MIRROR
(`crates/app/src/post/machine.rs`) restates it, and the script's
`machine` global is the flattened form of that. Law throughout:
ABSENT IS NOT ZERO — a limit that is unstated, null, zero, or
non-numeric reads as "not stated", the mirror states nothing, and
posts' `> 0` guards keep their silence. The app never judges an
unstated capability into existence.

## The file-form grammar

    {
      "general":    { "model": "...", "vendor": "Camcraft", "kind": "mill" },
      "kinematics": { "default": { "units": {...}, "parts": [ ... ] } },
      "controller": { "synced_configuration": { "parts": { "X": {...} } } },
      "tooling":    { "number_of_tools": N, "spindle_mount": "BT30", "default_holder": "BT30 ER20" }
    }

- `general.kind` ∈ `mill` | `lathe` | `mill-turn` | `plasma` | `wire_edm` | `sinker_edm`. The DECLARATION
  outranks the axis inventory (`kind()` checks the word first; an
  unknown word REFUSES the file at the door — never a silent demotion
  to inference). The inference, when no kind is stated: Y + a TURNING
  rotary is mill-turn, Y alone is mill, X+Z without Y is lathe — note a
  turning center with a C axis and no Y is a LATHE, not a mill-turn. A
  rotary is turning unless its stated direction leans (z² < 0.99·|d|²
  — the same tilt test the RTCP judgment and `can_tilt` read, one law
  at three sites): an XYZ machine with A/B trunnions or a tilt head is
  a MILL whose axes can lean, not a mill-turn. A rotary that a leaning
  rotary carries is not turning either (#1970): the C platter of an AC
  trunnion tilts with A, so an XYZAC table-table is a mill.
- `general.operator_side` (#2632, optional) ∈ `"-X"` | `"+X"` | `"-Y"` |
  `"+Y"`: the side of the work envelope from which the operator looks
  into it, named by the world axis that points from the envelope to the
  operator. The viewport draws an arrow and the text "Operator side"
  there. Unstated takes the default of the kind: `"+Y"` for a lathe (the
  lathe view shows the turning plane from there), `"-Y"` (the front) for
  each other kind. Any other word REFUSES the file by name. Display
  only: no check and no post reads it.
- `general.pallet_changer` (#5556, optional boolean): true when the machine
  has a two-pallet shuttle. Absent is false. A top-level `pallet_changer`,
  or a value that is not true or false, refuses the file by name. The
  mirror writes the same key, and the script reads `machine.palletChanger`.
  The LinuxCNC post (it declares `palletChange`) writes M60 only after a
  retract, and only for a change between the two named pallets. A third
  name, or a program that names a pallet on only some sections, is refused
  by name in the post. A script that does not declare `palletChange` gets
  a named engine warning for a stated `PARAM Pallet`.
- `wire_edm` / `sinker_edm` (#530, part of #290) are DECLARED only: no
  axis inventory infers an EDM. A wire machine needs X and Y (U and V,
  the upper guide, add taper); a sinker needs Z. Neither has a spindle
  or coolant - the head is the guides or the ram. No milling or turning
  op is admitted on either (`Family::admits`), and since #530 the post
  refuses by name an op whose setup's machine cannot run it, even when
  the machine was mounted after the op was made. The EDM section:

      "edm": {
        "lower_guide_z": 0.0, "upper_guide_z": 150.0,  // wire, machine Z, length unit
        "max_taper_deg": 15.0,                         // wire, (0, 90)
        "wire_diameters": [0.25, 0.20],                // wire, length unit
        "awt": true,                                   // wire, automatic threading
        "tank": "submerged", "flushing": "high",       // wire (#1499): submerged|non-submerged, high|low; unstated = set at the control
        "skim_flushing": "low",                        // wire (#2686): high|low, the flushing of each skim pass; needs "flushing"
        "orbits": [ { "kind": "circular", "word": "..." } ],  // sinker: circular|vector|planetary + the control's word
        "max_orbit_radius": 2.0,                       // sinker, length unit
        "pickup": "...",                               // sinker, the holder system's name
        "conditions": [ { "id": "C110", "gap": 0.02, "wire_diameter": 0.25, "role": "rough" } ],  // either kind (#531)
        "codes": { "condition": "...{id}...", ... }   // either kind: the control's EDM words (#533, #542)
      }

  `edm.codes` (#533, #542, #290 D5) holds the control's EDM words as
  templates, name -> text, filled by the post (`Machine.edm_codes`,
  read by `post::machine::edm_codes`): a name is a lowercase word
  (a-z, 0-9, `_`), a text is printable ASCII of at most 64 characters
  with no `(` `)`, or the file is refused by the name. A sinker post
  reads `metric` / `inch` (the unit word), `pickup` (`{tool}`),
  `reference` (`{offset}`, the electrode's pickup offset), `condition`
  (`{id}`), `depth` (the servo burn, `{z}` and optionally `{f}`),
  `side` (the lateral servo burn, all of `{x}` `{y}` `{z}` `{f}` required),
  and `end` (`SINKER_CODES`); the wire post (#533) reads its own names.
  The `side` coordinates are absolute endpoints in the work offset.
  The post converts coordinates and feed to the document's units.
  A Side Burn needs `side`; a straight burn does not. A
  code the post needs and the file does not state refuses the post by
  name. No vendor codes ship - fill them from the control's manual.

  Every key is optional and absent means NOT STATED (an op that needs
  it refuses by name). A garbled value refuses the file. The section is
  read strictly, every refusal BY NAME (#551 review): only a `wire_edm`
  or `sinker_edm` file states `edm` at all (on any other kind, declared
  or inferred, it refuses); a key outside the list above refuses
  (`edm.max_taper is not an edm key (...)`, never read as unstated); a
  wire file states only the wire keys and a sinker file only the sinker
  keys (`edm.orbits is a sinker_edm key; this is a wire_edm machine`);
  an `orbits` entry has only `kind` and `word`. Lengths are scaled to
  mm first and must still be finite (an inch `1e308` refuses by its
  key). Like plasma, an EDM head states no `spindle`, `live_tool` or
  coolant list (`post::machine::edm_refusals`, read by the reader and
  the Machines pane's validator alike); a rotary is allowed. No vendor
  values are shipped; the ALC400G's example starter set (#3214) is
  marked EXAMPLE in its description and its condition notes. The empty sinker template (`sinker-edm.mch`, #1135)
  is in the built-in library with the sinker post (`sinker-iso.cps`,
  #542): posting on it refuses by name for each missing `edm.codes` role
  until the user fills them. No wire machine is in the library yet (the
  wire's first post shipped with #533, `wire-iso.cps`); the wire
  template stays a test fixture (`crates/app/tests/edm/`, with
  `sinker-iso-dialect.mch` the synthetic codes the sinker post's goldens
  are posted against).

- `edm.conditions[]` (#531): the generator conditions the user states
  from their machine's manual. Only `sodick-alc400g.mch` ships rows
  (#3214): an example starter set, each row's `notes` starting
  `EXAMPLE`, for the user to replace. CamCraft reads only the
  geometry a path needs; power and flushing stay the control's, picked
  by `id`. Each entry is an object of these keys only (any other key
  refuses by name: `edm condition "C1" gapp is not a condition key`):

  | key | unit | rule |
  |---|---|---|
  | `id` | - | required. A word with no surrounding spaces, or a whole number ≥ 0 (`330` reads as `"330"`; `1.0`, `1.5`, `-3` refuse). Unique ignoring case and leading zeros: `"C1"`/`"c1"` and `"01"`/`1` are one selector and refuse as a pair. A lookup matches the id exactly as the table writes it. |
  | `name`, `notes` | - | words, free text |
  | `role` | - | `rough`, `skim` or `finish` |
  | `gap` | length | spark gap per side, in (0, 0.5] mm. On a wire, smaller than the wire's radius when both are stated; on a sinker, no larger than the undersize when both are stated. |
  | `wire_diameter` | length | WIRE only (refused on a sinker). In [0.02, 1] mm. When the machine states `edm.wire_diameters`, it must be one of them within 0.001 mm; when it states none, any wire in range passes. |
  | `undersize` | length | SINKER only (refused on a wire): the electrode undersize per side, in (0, 1] mm |

  Lengths are in the file's length unit, scaled to mm on the way in;
  the bounds and the finite check apply to the mm value. Every
  refusal names the condition id, the key and the unit (`edm condition
  "C1" wire_diameter: 50 mm is outside [0.02, 1] mm`). Every field but
  `id` is optional (absent = not stated; the op that needs it refuses
  by name, `Edm::condition`). An absent `conditions` and `[]` read the
  same: no table, and every EDM op refuses. `Machine::is_sane` applies
  the same rules to a hand-edited project file.

- `plasma` (#669) is DECLARED only, never inferred (its X/Y/Z reads as
  a mill), and the word carries rules both doors refuse BY NAME
  (`post::machine::plasma_refusals` - the reader the first, the
  Machines pane's validator all): no `spindle` on any head (each stated
  key named: `spindle.max_speed`, `spindle.power`, ...), no
  `live_tool`, no coolant list (station or tooling root), no rotary
  axis. X, Y and Z are required; Z is the TORCH LIFTER - the control
  owns pierce height, cut height and THC - so the machine check judges
  only X/Y travel and feed, and skips Z depth and rpm with a named note
  (`MachineCheck.notes`). The torch is Tool 1 (`tooling.number_of_tools:
  1`); its KERF is the torch tool's diameter, not a machine number
  (docs/decisions/669-plasma-kind.md). A plasma table states no
  `safe_retract` (its post retracts with G30). `tormach-1300pl.mch` is
  the shipped one.
- `kinematics.default.units`: `"length": "mm"` (or `"inch"`/`"inches"`
  — the factor multiplies EVERY distance and distance-per-minute at
  load; the checker stays mm-only), `"angle": "degrees"`.
- `kinematics.default.parts` is the physical tree — `table` and `head`
  parts frame it; `linear` and `rotary` parts are the driven axes
  (`collect_axes` walks it depth-first: the nest chain is the
  kinematics, the limit table is flat). The tree itself is read by
  `post::machine::parse_mch_tree` (#2583, `MachineTree`): each part
  with its `id`, its parent and its moving side - an axis with a `head`
  part below it moves the tool, each other axis moves the table. That
  reader refuses a part with no `id`, a repeated `id` and a `type`
  outside the four words, by the part id and the key. Each axis part:
  - `name` (or `id`) — the RS-274 LETTER for driven parts (see
    convention below); `X`/`Y`/`Z` map to their direction, other
    linear names are dropped by the mirror.
  - `travel`: `{ "min": a, "max": b }` — a stroke in PROGRAM
    coordinates, absolute world, not joint-local (the checker's
    traverse bands and collision sweep read these directly). Linear:
    mm (unit-scaled); rotary: DEGREES, never unit-scaled. Must be
    finite with `max > min` or the field is dropped. The file cannot
    know the work offset, so a linear slide of stroke L is written
    `-L..L` - the FULL stroke each way, never the machine-frame band
    (`-500..0` for a 500 mm column refuses every retract above the
    work origin, #457; the Tormach files follow the same rule).
  - linear only: `stroke` (#5767) - a number above zero, mm
    (unit-scaled): the physical length of the slide. `travel` judges each
    position; `stroke` judges the SPAN of every position that a program
    reaches in one set-up (one work origin), so X-300 to X+300 is refused
    on a 500 mm slide although both ends are inside `-500..500`. Leave it
    out where the length has no public source; no span is judged then. A
    zero, a negative or a non-number refuses the file, naming the axis.
    Where `stroke` is stated, a program that fits still gets a note: the
    file does not say where the preset stands on the slide.
  - linear only: `direction` `1` | `-1` (#373) - which way the slide
    moves for a + command; absent or null is `1`, and anything else
    refuses the file NAMING the axis. The program frame stays standard
    (ISO 841); the stated `travel` is the machine's own stroke, so an
    inverted axis is judged as `-v` against it. The post (#374) writes
    an inverted X / Y mirrored (sign, I/J/K, G2/G3, G41/G42) through a
    script that declares `axisInversion = true` (probing too only when it
    also declares `probeAxisInversion = true`, #392); an inverted Z or any
    other letter refuses posting by name. A rotary part's numeric `-1` refuses (a reversed
    rotary is not supported).
  - linear Z only: `safe_retract` (#495) - the Z, in MACHINE
    coordinates (the file's length unit, scaled like travel), a post
    rapids to with `G53 G0 Z..` before a tool change and at program
    end. Zero is a statement here, not "unstated": `0.0` says machine
    Z0 is the top of travel (every shipped Tormach file, `vmc.mch`,
    `tilthead.mch`; the mirror-form default `3axis-vmc.mch` states
    `"safeRetractZ": 0.0`). Absent or null is unstated, and the
    Tormach post refuses a non-Tormach machine that states none (the
    Siemens 840D post, #503, any machine that states none); a
    non-number, or the key on any other axis, refuses the file naming
    the axis. The mirror carries it as `safeRetractZ` (mm).
  - rotary only: `axis` `[x,y,z]` — the rotation direction; three
    finite numbers or the file refuses NAMING the axis (a garbled
    tilt vector must never read as "no tilt": the RTCP judgment rides
    on it). A stated zero vector refuses too. The vector's SIGN is the
    rotary's direction sense (#785): a 4th axis about X states
    `[1, 0, 0]` when a + A turns the tool right-handed about +X relative
    to the part (RS-274 / ISO 841 - the table turns the part the other
    way), `[-1, 0, 0]` when it turns the other way; the Tormach post
    negates its A words for the second. `tormach-770mx-microarc4.mch` is
    the shipped 4th-axis mill (an A about X, A travel unstated — PathPilot
    has no A soft limit per Tormach UM10587 / UM10864 / TD10749 and Hub
    readings, feed 360 deg/min from #796).
    `tormach-770mx-microarc4-right.mch` is the same unit on the right
    side of the table (#5666): the left-side file with `[-1, 0, 0]`.
    `resolution` is the
    positioning step (same scaling law as travel).
  - rotary that turns the WORK only (#804): `nose_to_axis` - how far
    the spindle nose sits above the rotary's centerline with Z at
    `safe_retract` (the file's length unit, scaled like travel). A
    rotary turns the work when no `head` part hangs below it (a table
    bolted to the bed); one that carries the head tilts the tool and
    may not state it. With WCS Y0 Z0 on the centerline, the program
    gate puts the retracted tool tip at `nose_to_axis` minus the tool
    length and refuses an op on a work-turning A about X whose tip
    there is inside the stock / part / turning fixtures' swept radius
    plus 5 mm - or whose machine states no `nose_to_axis` at all. A
    work-turning rotary with no `axis` vector takes its RS-274 letter's
    line (an A is about X and is judged, #813); one whose name is no
    RS-274 rotary letter refuses every op by name - state its `axis`.
    The
    microARC 4 file states 10.6 in: the 770MX's 13.75 in spindle nose
    to table (Tormach 770MX spec page) less the microARC 4's 3.15 in
    table to centerline (4th-axis comparison sheet 02/24).
    The same rotary states `axis_to_table` (#1107): its centerline's
    height over the face it is bolted to (same unit and scaling). The
    gate refuses an op whose stock / part / turning fixtures sweep
    within 5 mm of that face, and judges every fixed fixture over the
    work's X span by its box's distance from the line; unstated, or
    steel it cannot read (no facets, a box across the line), is named
    in the gate's not-judged line. The microARC 4 states 3.15 in.
  - trunnion kinematics fields (#1962, all optional, absent = unstated):
    `pivot: [x, y, z]` (rotary reference position in machine coordinates,
    scaled by file length units to mm; `[0,0,0]` is legal), child
    `offset: [dx, dy, dz]` (child rotary offset from parent rotary,
    scaled by file length units to mm), `zero_offset` (degrees from
    kinematic 0 to machine home 0, never unit-scaled), `rollover`
    (boolean: controller 0..360 deg wrapping), and `sign_convention`
    (`"tool_rh"` | `"table_rh"`, also accepted on `kinematics.default`
    or `controller`; unstated defaults to `"tool_rh"` per ISO 841 so
    checker and post agree). Parent-child nesting order in
    `kinematics.default.parts` is preserved via `AxisLimits.chain_order`
    (read in order by `Machine::rotary_axes()`) and `AxisLimits.parent` even
    when `controller.synced_configuration` sorts `Machine.axes` differently. The Machines pane edits
    `pivot`, `offset` (on a rotary that a rotary carries, or wherever stated), `zero_offset`, `rollover`
    and `controller.rtcp` (#1970); an empty field removes the key. `ac-trunnion-mach4.mch` is the
    shipped XYZAC example for the Mach4 post: every number in it is invented and its description
    starts EXAMPLE, so the user replaces them with measured values. Invalid vectors, types, or rotary
    keys on linear parts refuse by name. A B about Y that rides on a table A about X, with no
    `travel` and an explicit `rollover: false`, is an endless multi-turn axis (#7522): the shared
    tilt-chain solver gives it the stream's B plus the whole turns nearest to the held B, so a cut
    across B 180 does not turn back; `horizontal-ab-5axis-g550style.mch` states it.
  - `type: "head"` parts carry the spindle and station, first match
    wins: `spindle { min_speed, max_speed }` rpm, `power` kW (stated,
    not judged — the sheet renders it, no model consumes it),
    `body_diameter`/`body_length` for the envelope checks (a cylinder
    from the holder top, which is the gauge line), `body_nose_only`
    (#7251: `true` | `false`, anything else refuses the file by name;
    `true` says the stated body is the spindle nose only and a wider
    head above it is not stated - the nose is judged, and each op
    beside workholding gets the "spindle head above the nose not
    checked" line; the PCNC 770 and PCNC 1100 files state it),
    `body_source` (free text the reader never reads: the public
    documents the body was taken from),
    `rigid_tapping` (#786: `true` | `false`, anything else refuses the
    file by name; absent is "not limited" - a stated `false` makes the
    program gate refuse every tap cycle by name, whatever the post; the
    Tormach mills, routers and lathes state it - the lathes from their
    G33.1 rigid-tap pages, #795; `mikron-wf3-dcm-linuxcnc.mch` states
    `rigid_tapping: false` - its published HAL does not connect the
    spindle index to the encoder's index-enable pin, which G33.1 needs -
    with manual tool change and flood-only coolant for the LinuxCNC
    post, #3244); `direction_output` (#4292: `true` | `false`, anything
    else refuses the file by name; the control has a spindle direction
    output - only a stated `true` lets the Grbl 1.1 post write `M4` for
    a reverse section, and unstated or `false` keeps its refusal by
    name; no shipped file states it); and
    `tool_station { max_tool_length, max_tool_diameter, coolants,
    change_drop, change_reach }`. `change_drop` (optional, a length of 0
    or more, anything else refuses the file by name) is how far an
    automatic change pulls a tool's gauge line below the spindle nose at
    the bottom of its stroke - a side-mount arm pulls the tool down out
    of the taper before it turns; `change_reach` is how far the
    changer's own steel stands below the nose there. On a machine with a
    rotary that turns the work, the program gate judges each change
    against the swept work like an index (`posting_index_swing`);
    unstated, changes are not judged.
    Separately from first-match, the checker also COUNTS (M5.3 C):
    `Machine.spindles` is how many head parts anywhere in the tree
    state a spindle — the handoff gate reads it (`PART TRANSFER` to a
    second station on a one-spindle machine is a named refusal at the
    program gate). A file stating no spindle keeps `None`: the
    unstated-limit law again, never a guessed `Some(1)`.
  - `live_tool` (issue #33), on the tool station: `{ "c_axis_on",
    "c_axis_off", "spindle_on", "spindle_off" }` - the builder's words
    that engage the spindle as a positioned C axis, release it, start
    the live tool (the post appends `S<rpm>`) and stop it. No public
    standard fixes them, so a post never guesses: all four non-empty,
    or the machine states none and a C-axis live-tool section is
    refused by name. The mirror carries them as
    `head.liveTool { cAxisOn, cAxisOff, spindleOn, spindleOff }`.
  - `coolants`: entries are `{ "name": "Flood", "mCode": "M8" }` (the
    M-code is the machine's own word — string `"M8"` or bare number
    `8`, both normalized to `M8`; `mcode` spelling reads too) or a
    bare NAME string: a named option with no code rides CODELESS, and
    a post that cannot find the code stays silent rather than invent
    `M8`. The stop pair is the fixed M9, not a per-machine number, so a
    file never states an off word: the Doosan post stops its coolant with
    M9 alone and writes no pump-off pair (#7292). Codeless is legal
    grammar, but a SHIPPED file states no codeless entry: Save / Save As
    in the machine editor refuse one (`machine::draft::codeless_coolants`,
    #869), and entering a code to clear that refusal is how a wrong word
    gets into a file.
    The names the posts read are `Flood`, `Mist`, `Through-spindle`
    and `Through-tool` (`machine::COOLANT_KINDS`, the machine editor's
    pick list; #150) - compared case-blind, spaces and underscores
    reading as hyphens, so `Through spindle` reads. A Flood op takes
    the first Flood entry, else the first coded entry of no other known
    kind (a shop's own `Brine`); a list stating only other kinds has no
    flood code and a Flood op on it is refused by name. A file that
    keeps its list at `tooling.coolants` instead of on the station also
    reads. **The code is the control's own word, taken from its manual
    (#7292).** Read the M-code table before writing one, because a wrong
    word still runs: the Doosan DNM files state `Flood: M8` and
    `Through-tool: M07` because the DN Solutions MV0009OPE241 Part 5
    table (printed pp. 174-175) gives M07 as THROUGH THE SPINDLE
    COOLANT ON, M08 flood ON, M09 coolant OFF, M12 shower ON - and M88
    as SPINDLE LOW CLAMP and M89 as SPINDLE HIGH CLAMP, two words a real
    DNM acts on, so posting M88 for a through-tool ask clamped the
    spindle low. That table lists no mist code, so these files state no
    `Mist` entry at all and a mist ask is refused by name: a codeless
    entry would block Save (above), and `M07` would post the wrong
    fluid. A project or user machine file saved from the old files still
    states `Through-tool: M88` / `Mist: M7`, so the Doosan post itself
    refuses every code the manual gives another function to, by name,
    and posts no word.
  - `default_coolant` (#3124, optional), on the tool station beside
    `coolants` (or at `tooling.default_coolant` beside a root list): the
    coolant a NEW operation starts on - `Off`, `Flood`, `Mist`, `Air` or
    `Through-tool`, read with the spelling law above. Unstated or null,
    a new op starts on Flood where the list can post one, else on the
    first coded entry's mode (`CoolantMode::machine_default`). A word
    that names no mode, a value that is not a string, or a mode the
    coded list cannot post refuses the file by name; `Off` always reads,
    and `Flood` reads on an empty list (no list: the posts refuse no
    flood ask there).
    The Grbl, grblHAL, TinyG and Sienci AltMill files state `Off`: the
    controller has the M8 and M7 pins, but most of these routers have no
    flood coolant. An operation keeps the coolant it stores, and a
    project keeps its own copy of the machine: a document saved before
    the key existed starts new ops on Flood until the machine is loaded
    again. A stored machine (project, `edit_machine`) is judged by the
    same rule (`Machine::default_coolant_refusal`).
- `kinematics.default.urdf` (#3638, optional object): the URDF machine
  model of the file, and the URDF joint that each axis letter drives.
  A file that states no `urdf` reads as before. `parse_mch_tree` reads
  the block into `MachineTree.urdf` (`UrdfSpec`); `parse_mch` and
  `Machine` do not read it. This reader opens no URDF file.
  `camcraft-sim check --machine` (#3641) loads the URDF file from the
  folder of the `.mch` file, and each mesh from the folder of the URDF
  file. A missing or bad URDF file or mesh refuses (exit 1); it never
  falls back to a generated model. The machine-part collision is judged
  on the URDF bodies. The `travel` stays the program limit; a move past
  a URDF joint `<limit>` fails as "mechanical limits".

      "urdf": {
        "file": "cell/mill.urdf",
        "joints": { "X": "slide_x", "Y": { "joint": "slide_y", "sign": -1, "zero": 12.5 } },
        "root_frame": { "offset": [0, 0, 100], "rpy": [0, 0, 90] },
        "tool_link": "spindle_nose",
        "table_link": "table_top"
      }

  - `file` (required): the relative path of the URDF file, not empty.
    An absolute path (`/...`, `\...`, `C:...`), a null byte and a URL
    (`http://`, `https://`, `package://`, each `scheme://`) REFUSE.
  - `joints` (required): an object keyed by axis letter. The letter is
    read without its case, as in `controller.synced_configuration.parts`.
    A value is a joint name (`sign` 1, `zero` 0), or
    `{ "joint": "<name>", "sign": 1 | -1, "zero": <number> }`. `zero` is
    the joint value at axis zero: the file length unit on a linear axis
    (scaled to mm), degrees on a rotary axis (never scaled).
  - `root_frame` (optional): `{ "offset": [x, y, z], "rpy": [rx, ry, rz] }`,
    the URDF root link in machine coordinates. `offset` is scaled to mm.
    `rpy` stays in degrees. An unstated vector is zero.
  - `tool_link` and `table_link` (optional): URDF link names, not empty.
  - Refusals, each by name (`urdf_refusals`, the one list for
    `parse_mch_tree` and `validate_text`):
    - an unknown key in `urdf`, in `root_frame` or in a joint entry;
    - a driven axis (`linear` or `rotary` part) with no entry in `joints`;
    - a letter in `joints` that is not a driven axis of `parts`;
    - a letter stated twice (`"x"` and `"X"`);
    - two letters with the same joint name;
    - a `sign` that is not 1 or -1, or a `zero`, `offset` or `rpy` that
      is not finite (also after the conversion to mm);
    - a file that states `urdf` and a per-part `body` (#2591).
- `controller.synced_configuration.parts` is keyed BY LETTER:
  `{ "coordinate": i, "max_normal_speed": r, "max_rapid_speed": r }`.
  The kinematics tree decides WHICH axes exist; this table says how
  fast they go (mm/min for linear — deg/min for a rotary, and those
  deg/min NEVER mirror into a prismatic field: the unit-lie law) and
  `coordinate` is the display/sort order (0=X, 1=Y, 2=Z, rotaries
  from 3 up). A letter absent here simply has unstated rates.
- `controller.rtcp` (#1962, optional boolean): when `false`, the mirror
  sets `machine.rtcp = false` even if a rotary tilts off Z (so RTCP
  posts like `fanuc.cps` and `doosan-dnm.cps` refuse `G43.4` while
  CAM-side IK posts receive the full rotary chain). Absent infers
  controller RTCP geometrically from rotary tilt vectors.
- `controller.identity` (#3181, optional object) records the installed
  control model and its exact NC software identifier. For example:
  `{"model":"iTNC 530","nc_software":"340490-03"}`. Both are strings.
  Optional `installed_options` lists distinct option identifiers as
  strings. An absent list means unknown; `[]` means none installed.
  The file states facts only. Each post decides which documented
  releases and operations it serves.
- `controller.haas_control` (#5083, optional string) states the Haas
  control generation as `classic` or `ngc`. With **From machine**
  selected, the Haas post uses the stated generation or falls back to
  NGC when the field is absent. The Haas VF-7 Classic template states
  `classic`.
- `controller.grbl_control` (#7321, optional string) states the sender
  that runs a Grbl 1.1 program. The one value is `carbide-motion`: the
  Grbl 1.1 post then refuses by name each `M0` stop that it would write
  (a tool change after the first tool, a Program stop after an
  operation), because Carbide 3D's guide "Supported G-codes" lists `M6`
  as the tool change of Carbide Motion and `M0` as program pause and
  end. A one-tool program without a stop posts as before. Any other
  value is refused by name. The three Shapeoko 5 Pro files state it.
- `controller.sinumerik_language` (#7076, optional string) states the
  NC language mode for `sinumerik.cps` as `siemens` or `iso_dialect_m`.
  Unstated keeps `iso_dialect_m` (ISO G73, G80-G89, #4313). With
  `siemens` (or post option `language: "siemens"`), `sinumerik.cps`
  writes native SINUMERIK hole cycles (`CYCLE81`-`CYCLE85`), writes
  no ISO `G73`/`G80`-`G89` words, and refuses unsupported cycle forms
  by name. Any other value is refused by name.
- `controller.sinumerik_cycle832` (#7076, optional boolean) enables or
  disables `CYCLE832` high-speed smoothing in `sinumerik.cps`. When
  `false` (or in `siemens` mode when `controller.identity` states an
  840D powerline `nc_software` below 6.5 and `sinumerik_cycle832` is
  unstated), `sinumerik.cps` suppresses `CYCLE832` and notes
  `SMOOTHING NOT WRITTEN` once when smoothing is requested.
- `tooling.tool_change` (#3181, optional string) is `manual`,
  `manual-retract-top`, or `changer`. The middle value requires the
  physical upper change position before manual tool release. A post
  must verify whether its proposed procedure serves the installation.
- `tooling.manual_change_verified` (#5258, optional object) states the two
  installation facts that a `manual-retract-top` sequence depends on:
  `{ "m92_is_change_position": true, "halts_on_m0": true }`. The first says
  that the M92 Z datum is the physical upper change position. The second
  says that the control halts the program on M0. The machine owner states
  each one after a check at the machine. Both keys are required and both
  are booleans; another key, a missing key or another type refuses the
  file by name. Both Heidenhain posts refuse `manual-retract-top` unless
  both are true, and name each missing flag. The Fehlmann Picomax 55 file
  states both.
- `tooling.d_number` (#4143, optional string) is `first-edge` or
  `tool-number`. It tells a post that writes a D word in the tool call
  (the Siemens 840D post) which offset data block to select. Unstated
  reads `first-edge`: D1, the first cutting edge of the active tool
  (840D sl Fundamentals, section 6.6, "D number = cutting edge number").
  State `tool-number` only for a control set to free D numbers where the
  shop gives each tool the D number equal to its T number.
- `tooling.change_call` (#7077, optional object) is the NC word a Siemens
  840D installation calls to change the tool, for example
  `{ "call": "L6", "d_after": true }`. It is not `tooling.tool_change`:
  that key stays the physical procedure (`manual`, `manual-retract-top`
  or `changer`). `call` is an 840D subprogram name: `L` and 1 to 7
  digits, or a name whose first two characters are letters (or `_` and
  a letter), then letters, digits or `_`, at most 32 characters. Any
  other word refuses the file by name: a space, a semicolon, a
  parenthesis, and also a one-letter NC address word such as `D0`,
  `Z5`, `M30`, `G53` or `T2` (the control would run it as a command). `d_after` is a boolean;
  unstated is false. Unstated object: the 840D post writes one block
  `T n D M6`. Stated with `d_after` false: `T n D` then the call. Stated
  with `d_after` true: `T n`, then the call, then `D`. The program header
  and the setup sheet name the call.
- `controller.work_offset_max` (#4088, optional whole number 1..255) is
  the highest work offset that the control holds. On a Heidenhain
  control it is the last row of the preset table (`PRESET.PR`): a table
  with rows 0..5 states 5. The post engine refuses a higher offset by
  setup name, for each post. Unstated keeps the post's own limit. A
  value above the post's limit does not raise that limit.
- `controller.path_tolerance` (#5763, optional length above 0, in the
  file's length unit like `arc_tolerance`): the largest corner blending
  that the work on this machine allows. The post read-back holds each
  cutting move of a program to it (exact stop, or a `G64 P` at or below
  it) on a control whose tolerance word it reads. Unstated or null: no
  such check. Any other value refuses the file by name. It is not given
  to a post script, so it cannot change posted output.
- `controller.post` (#2374, optional string): the name of the built-in
  post (`posting::BUILTINS`) that writes this machine's programs. The
  Setup page offers it when the machine is mounted and the setup posts
  with another registry post; it never changes a setup's post by itself
  and never offers over a `.cps` file post. The validator refuses, at
  this key, a name that is not a built-in post or a post that does not
  serve the machine's kind; the reader refuses anything but a non-empty
  string. A shipped file states it only where its pairing is known.
- `tooling.number_of_tools`: DISTINCT tool positions the program may
  call (a double-tier of the same 40 stations is 40, not 80); a
  program asking for a tool number above it is a checker refusal.
- `tooling.spindle_mount` / `tooling.default_holder` (#828, both
  optional): the holder system the spindle takes (`BT30`, `BT40`,
  `CAT40` or `TTS` - the R8 spindle of a Tormach PCNC/M mill takes TTS
  holders) and the built-in holder-library entry a NEW tool on the
  machine starts with (`"BT30 ER20"`, the tool editor's own name). Both
  refuse BY NAME at the reader and in the Machines pane: an unknown
  mount or holder, a non-word, and a holder whose taper is not the
  stated mount (a straight-shank chuck names no mount). The default is
  applied only when a tool is added (GUI, MCP `add_tool`), in the add's
  own undo step and named in its status/reply; existing tools never
  change, and a holder that cannot take the tool's shank is left off
  with a named note. `tooling.mount_source` is free text the reader
  never reads: the public page the mount was taken from.
- `tooling.reserved` (#2604, optional list): controller tool selectors
  that a cutting tool must not take. Each entry is
  `{ "number": n, "name": "...", "use": "probe" | "tool_setter" }`.
  State `number`, `name`, or both. `number` is a whole number in
  1-99999 (T0 clears the spindle). `name` is printable ASCII with no
  surrounding spaces, and compares without ASCII case. The reader refuses
  BY NAME (`tooling.reserved[i]...`): an unknown key, a missing selector,
  another `use`, a number out of range, and a number or name stated two
  times. Absent reserves nothing. A cutting tool on a reserved number or
  name refuses at each tool command, at verify and at post; a probe can
  take a `probe` entry. A shipped file states an entry only where a
  public manual of the maker names the pocket: name that document in the
  file.

## What the script sees

`mirror()` restates the checker form in the static grammar:
`kinematics.static.axes[] { letter, direction, speeds{rapid,normal} }`
(linear only), `kinematics.static.rotaries[] { letter, type,
direction, travel[min,max] }` (geometry only — no speeds), and
`kinematics.static.head.spindle.max` + `head.toolStation.coolants`.
`script_props()` then flattens it into the `machine` global:
`name`, `capabilities`, `rapidRate` and `feedRateMax` (the MAXIMA over
stated LINEAR rates — absent everywhere → 0 → silence, never a fake
ceiling), `spindleMax` rpm, `coolants[]`, `rotaries[]
{name, direction, travel}`, and `rtcp`.

- `spindleMin` gives the minimum spindle speed in rpm, or zero when unstated.
- `controllerIdentity`, when stated, has `model`, `nc_software` and an
  optional `installed_options` list. An absent list means unknown. An empty
  list means the installation has no options.
- `haasControl`, when stated, is `classic` or `ngc`. The Haas post reads
  this value in **From machine** mode.
- `heidenhainDialect`, when the machine states a controller identity, is
  the result of the HEIDENHAIN dialect resolver (#4095,
  `camcraft_post::post::heidenhain_dialect`): the profile name and its
  capability flags, or `{ "error": "<why>" }` for an identity that the
  table does not know. Each HEIDENHAIN post refuses by name what it cannot
  serve. Other posts ignore it.
- `linearAxes` lists the linear axis letters when the machine states a
  controller identity. It includes additional linear axes, such as W.
- `toolChangeMode`, when stated, is `manual`, `manual-retract-top` or `changer`.
- `manualChangeVerified`, when stated, is the `tooling.manual_change_verified`
  object with its two booleans (`m92_is_change_position`, `halts_on_m0`).
- `toolChangeCall`, when stated, is `{ "call": "<word>", "dAfter": true|false }`
  from `tooling.change_call` (#7077). The Siemens 840D post writes that
  word instead of `M6`. Absent when the file states no call.

`rtcp` defaults to GEOMETRIC derivation: true iff some rotary states a
direction that is not the Z column (z² < 0.99·(x²+y²+z²)) AND
`controller.rtcp` is not `false` (#1962). A C table ([0,0,1]) is not
RTCP; a trunnion or tilted axis without `controller.rtcp: false` is; an
AC trunnion with `controller.rtcp: false` keeps `machine.rtcp = false`
and carries `parent`, `pivot`, `offset`, `zeroOffset`, `rollover`, and
`signConvention` across the mirrored `rotaries` chain in parent-child
order. A post may output `G43.4` / controller RTCP only when
`machine.rtcp === true`.

## The axis-lettering convention

RS-274: rotation about X is `A`, about Y is `B`, about Z is `C`; the
letters in a `rotaries` list are these, not shop names. A slide is a
slide even if the shop calls it a fourth axis; the stream's `A/B/C`
PARAM words (docs/CNC-INTERMEDIATE.md) address the same letters — a
machine with no `C` part must not make a post emit one; the tilted
record is refused instead.

## Registering a library machine

1. Write the `.mch` here with its provenance header comment
   (JSON `//`-style notes ride the loader's tolerance; the shipped
   files carry theirs in `vendor`/`model` and this style section).
2. One `("<Name>", include_str!(...))` line in `MACHINES`
   (`crates/app/src/posting.rs`; `vmc.mch` stays DEFAULT_MCH — entry
   order is not law, the names are what the picker reads).
3. The library test parses every entry BOTH WAYS (file form and
   mirror) and asserts declared kind == inferred kind, so a
   half-registered or self-contradictory definition fails the suite,
   not the shop.
4. Gate: `cargo test -p camcraft-app --test machine --test posting
   --test machine_library` (the last runs the Machines pane's validator,
   `app::machine::validate`, over every library entry - #287),
   plus a CLI smoke — `post.exe --machine <name>.mch <post>.cps
   <file>.cnc out.nc` over a committed golden stream (a 5-axis
   definition should drive the refusal path in fanuc.cps's `tilt()`
   on a tilted golden, and the G43.4 path with `--trace`).

## Style

2-space JSON, keys in the order above, numbers plain with a decimal
point (`30.0`, `0.001`). Model names are shop-uppercase words ("VMC
3-AXIS", "MULTITASKING 5-AXIS", "TURNING CENTER 2-AXIS") —
`vendor = "Camcraft"`, per the M4.3 naming law. Nest as the machine
moves: the standard chain nests Y in X in Z (or off the table for a
trunnion); `base`/`table` roots, `head` beside the axes.
