# AGENTS.md — how to write a `.cps` post

Companion to the root AGENTS.md; it inherits every law there (Prime
Directive, clean-room protocol, everything-is-a-command). Provenance of
this folder: original scripts, specced from public G-code standards
(RS-274 / ISO 6983) and published control programming manuals for
BEHAVIOR only — no vendor `.cps` text, template, or post file was read,
adapted, or paraphrased. Each file starts with a provenance comment
naming its sources; a new post must not ship without one.

## What a `.cps` is

Plain JavaScript, evaluated once with the engine's PRELUDE prepended
(`crates/app/src/post/js.rs`). No module system, no host calls beyond
the prelude's functions. The consumer is `crates/app/src/post/` — the
in-app post gate (`app::posting`) and `post.exe`. The record stream it
consumes is specced in `docs/CNC-INTERMEDIATE.md` — read that first;
the property table there is the vocabulary, this file is the grammar.

Manifest: top-level assignments only — `description`, `vendor`, `legal`,
`certificationLevel`, `minimumRevision`, `extension`, `setCodePage`,
`capabilities`, `serves`, `coolantModes`, `programUnits`, `endUnits`, `liveTooling`, `afterModes`, `axisInversion`, `probeAxisInversion`, `threadHands`, `workOffsetIndex`, `workOffsetMax`, `continuousThreading`, `taperThreading`, `rotariesBeforeTraverse`, `uprightReturn`, `manualToolChange`, `trunnionInverseKinematics`, `trunnionDatum`, `leftHandTapping`, `traverseAtAxisTop`. All but `serves` and the last eighteen are
text the engine reads none of; `serves = ["plasma"];` (#1266; one word or a list of kind words: mill, lathe, mill-turn, plasma, wire_edm, sinker_edm) names the machine kinds a script of the user's own posts to - the app refuses it by name on any other kind, and a script that states none is accepted only on a mill (non-turning dialect), a lathe (turning) or a mill-turn, never on a plasma table or an EDM; shipped posts are judged by registry name and need no `serves`; `programUnits = "mm inch"` (#902) says
the script writes the program in the document's unit -
`postOptions.Units`, `"mm"` or `"inch"`, absent = mm: the dialect's
unit word (G21 / G20, the 840D's G710 / G700) before any motion, every
length / 25.4 at four decimals and every feed in in/min, angles,
seconds and rpm as they come - and an inch document on a script whose
`programUnits` lacks `inch` (Carvera and Heidenhain say `"mm"`) is
refused by name before any hook runs; `endUnits = "G20 G21"` (or
`"G700 G710"`, or `"note"` when a dialect cannot switch units at program
end and notes the ask once instead, #2189) states how the script handles
`postOptions.EndUnits` (`"inch"` / `"mm"`) - a script without `endUnits`
is refused by name when `EndUnits` is set, and the UI offers the picker
only when two unit words are declared; `explains = "paren"` or `"semi"`
(#1386, optionally `commentMax`, the longest comment the control keeps,
delimiters included, 60 when unstated) says the script's `block()`
appends `explain(words)` after its words - the PRELUDE helper that
returns `""` unless the document's Explain G-code option is on, and
applies the comment guards itself (printable ASCII, no delimiters, the
active-keyword lead, the length cap) - and Explain on a script that
states no form is refused by name before any hook runs; a control that
reads a word differently from the mill table states it (#1399):
`explainWords = { G99: "FEED PER REVOLUTION", G50: { said: "SPINDLE
SPEED LIMIT", takes: "S" } }` (a text, `""` to leave the word
unexplained, or a word explained only beside the value word it folds
in) and `explainTool = "station-offset"` (a lathe T0101 is tool 1,
offset 1) - a malformed table is refused by name when Explain is on;
never read
`machine.units` for the program's unit, it is only the unit the
machine file was written in; `workOffsetIndex = true` (#931) says the
script reads `PARAM WorkOffset` as the 1-based offset number and writes
its own word for it, up to `workOffsetMax` (6 when unstated) - the
engine refuses a higher offset by setup name; without the flag the
script receives the word `G54`..`G59` for offsets 1-6 and the engine
refuses any offset above 6. A flagged script also defines
`workOffsetName(n)`, its control's name for offset n (display only).
Every shipped post sets it. An extended word (`G59.1`, `G505`...) is
written only where the control's public manual is cited (tormach.cps,
tormach-lathe.cps and tormach-plasma.cps: the LinuxCNC G-code
reference's G59.1-G59.3);
`threadHands = true` (#629) says the script
reads `PARAM SpindleDirection` and states a thread's hand (M04 when the
helix needs the spindle reversed) - without it the engine refuses a
reverse-spindle thread section by name (fanuc-lathe.cps and tormach-lathe.cps set it); `leftHandTapping = true` (#5137) says the script reads `PARAM TapHand left` (a left-hand tap) and writes a left-hand tapping cycle (G74 under M4) - without it the engine refuses the section by name (haas.cps sets it); `rotariesBeforeTraverse = true` (#3100) says the script turns the rotaries to each section's pose at the safe Z before its first X/Y traverse - the first-traverse law then reads the work at the operation's own pose, not at every pose the previous program can leave; a script without it is read the strict way, a user's own script that declares it is taken at its word with a note on the path, and each shipped post that declares it has a posting test of the real order (tormach.cps and haas.cps set it); `uprightReturn = true` (#3477) says the script retracts to a safe height and commands the rotaries to zero at the start of each section that follows a tilted section, before its first X/Y traverse - without it the engine refuses by name a section that opens with no stated angle after a section that left a rotary off zero, and each shipped post that declares it has a posting test of the real order (`crates/post/tests/script_rotary/upright_after_tilt.rs`; fanuc, doosan-dnm, haas, mach4 and tormach set it; `uprightReturnModel = "<model>"` beside it (#8076) limits the declaration to the machine of that model name - on any other machine the script is read as one that does not declare it; fluidnc.cps sets it); `traverseAtAxisTop = true` (#5769) says the script, in each section, retracts the tool axis to the top of its travel, stops for the operator's check of the tip height and the X/Y path, makes the first X/Y traverse at that top, and descends to the programmed start only in the column of the start point - the live first-traverse recheck at post time then reads the clearance height against the stock top and against the steel in that column only, not against a fixture elsewhere; a script without it is read the strict way (the first X/Y traverse at the clearance height), a user's own script is read the strict way also when it declares it, and each shipped post that declares it has a posting test of the real order (`crates/app/tests/klartext_builtin/axis_top_traverse.rs`, `docs/decisions/5769-live-first-traverse-recheck.md`; only heidenhain-klartext.cps sets it); `manualToolChange = ["manual-retract-top"]` (#4085) lists the manual tool change modes (`tooling.tool_change`: `manual`, `manual-retract-top`) for which the script writes a stop and the operator checks at each tool change - on a machine that states a manual mode the script does not list, the engine refuses by name, with the post and the machine, before any hook runs (`crates/post/src/post/manual_change.rs`; heidenhain.cps and heidenhain-klartext.cps list `manual-retract-top`; richauto.cps lists `manual` and writes the change only with its `ReadT` option, #4290; linuxcnc.cps lists `manual` and refuses `retractMode: "none"` by machine name; its `g53`, `g28` and `g30` options write a retract before M6 and the stop, #4548); a script that lists a mode also refuses by name each installation its sequence was not verified for, because the retract and the stop depend on machine parameters (#4114, #5258: both Heidenhain posts accept `manual-retract-top` only on a machine whose file states `tooling.manual_change_verified` with both flags true, and name each missing flag); `trunnionInverseKinematics = true` (#3590) says the script posts a simultaneous 5-axis section on a non-RTCP AC table-table machine (`controller.rtcp: false`) from the engine's pre-compensated stream: each motion hook reads machine `X Y Z A C` (B is 0), solved by the shared Rust IK (`crates/post/src/post/trunnion_ik.rs`), and each feed block's inverse-time feed as `properties.InverseTimeFeed` (min^-1, for G93; null on a rapid and on the section's first positioning block; `FeedRate` keeps mm/min), and a solved pose outside the stated linear travel (program coordinates, the posted XYZ, as `assets/machines/AGENTS.md` states the travel) is refused by name; each rapid that turns A or C is subdivided as a feed is, and a section starts from the pose and C winding that the last solved section left (after a tilted pose that the pass did not solve, the section is refused by name) - without it the engine hands the script the stream unchanged, and no shipped post sets it yet; `trunnionDatum = true` (#3592) says the script reads the setup's trunnion mount (`PARAM TrunnionAPivot`, `TrunnionWcsOffset`, `TrunnionWorkDatum`, each `X Y Z` in mm, an absent one keeps its default) and writes each block of the section, upright or tilted, from that work datum - without it the engine refuses by name a section that states one of the three, except a simultaneous section that the `trunnionInverseKinematics` pass posts; a script that declares the two flags must not shift a section that the pass has compensated (`crates/post/src/post/trunnion_mount.rs`, pinned by `crates/post/tests/script_rotary/setup_trunnion_mount.rs`; mach4.cps sets it); `liveTooling = true` (issue #33) says the
script voices a `PARAM LiveTool` section - C-axis live-tool work, the
stream's X Y Z the part-frame tip and C the stated spindle angle - and
without it the engine refuses such a section by name (only
fanuc-lathe.cps sets it); `partInSpindle = true` (#4486) says the script
writes a `PARAM PartInSpindle` section - the mill spindle holds the stock
and the section's tool stands on the table: the stock's `G43 H<PartInSpindle>`,
the station's `WorkOffset`, the spindle word of `PARAM TableStationSpindle`
(`M3` / `M4`), no tool change, and X as a radius (the engine lays the
section onto the XZ meridian and mirrors a `+X` station before the script
reads it, `crates/post/src/post/table_station.rs`) - and without it the
engine refuses such a section by name (only tormach.cps sets it); `coolantModes = true` says the script reads `PARAM
Coolant` (#150) - without it the engine refuses a section asking Off,
Mist or Through tool by name, since the script would post its own
flood. Every shipped post sets it. `afterModes = true` says the script
reads `PARAM AfterOperation` (#110) - without it the engine refuses a
section asking Optional stop, Program stop or Go home by name, since
the script would run straight on into the next tool. Every post
that writes it sets it. `axisInversion = true` (#374) says the script's
output on the engine's mirrored stream (an inverted X / Y: negated
coordinates, centres and origin, CW/CCW reversed in a plane holding one
inverted axis, the comp side swapped) is verified by goldens and the
controller-interpretation test - without it a machine with an inverted
axis is refused by name. Each built-in mill post sets it (#2475: the
other dialects are verified by the trace test
`crates/post/tests/script_wcs/wcs_flip_dialects.rs` and its goldens). The same flag covers a
flipped WCS axis (#1649, `PARAM WcsFlip`): the engine mirrors that
section the same way (a helical arc included), and a script that sets
the flag writes a note that names the flipped axes. `probeAxisInversion =
true` (#392) says the script's probing blocks on that mirrored stream
(negated touch target and trip, back-off delta, found expected values)
are verified by the macro-B interpreter on a simulated inverted machine
(`crates/app/tests/inverted_probe.rs`) - without it probing on an
inverted axis is refused by name. Fanuc and Haas set it. `continuousThreading = true`
(#419) says the script posts a thread pass's chip-break dips (`PARAM
ChipBreakDips`: half-turns whose radius changes) as segments of one
unbroken synchronized chain, on a control whose own manual states that
consecutive threading blocks keep spindle sync with no new index wait -
cite that manual section in the script's header before setting it.
Without it the engine refuses the section by name. Only fanuc-lathe sets
it (FANUC B-64304EN-1 §3.2 / §3.4). `taperThreading = true` (#5565) says
the script writes a tapered thread (`PARAM TaperThread`, the THREAD
record's `Taper`) with its control's taper words; without it the engine
refuses the section (PARAM or THREAD TAPER) by name - never a straight thread in its place. Only
fanuc-lathe sets it (G32 X Z F on every half-turn, the G76 R word). The file-viewer's about box reads
the text ones, and every shipped post carries them.
New files: `vendor = "Camcraft"` (the M4.3 naming law — the shipped
five still carry the old label; do not copy that line's value).

Explain coverage (#1389): Sinumerik declares `explains = "semi"`.
grblHAL, TinyG, Carvera, PathPilot plasma and lathe, and generic ISO
wire and sinker EDM declare `"paren"`. These posts append a comment
only when the complete line fits within 80 characters. They never
shorten executable words. Machine-supplied EDM codes stay unexplained:
wire passes `true` as the second `block()` argument, and sinker writes
them through `emit()`. Heidenhain and Sodick declare no form and refuse
Explain by name. Heidenhain's comment placement beside its exported
`*` terminator is unconfirmed. Sodick's `T91` and `T90` are wire
commands, which the shared tool decoder cannot describe. Do not enable
either post until its syntax and word meanings have dedicated support.

## The hook contract

The engine calls, in this order, only the hooks you define (full
argument semantics in `docs/CNC-INTERMEDIATE.md`):

| hook | fires |
|---|---|
| `onOpen` | once, before all records (write the header here; the global `program` is the program's identity (#258): `program.number` - the document's number, 1 when it states none, counting up per file when posting one file per operation (#111; `programNumber` holds it too) - `program.numbered` (the document stated it: a dialect whose default header writes no number keeps writing none) and `program.comment` (the document's program comment, `""` for none - write the machine's name then, as before). Write them in the dialect's own form (O-word, program name, header comment), clean the comment to the dialect's comment-legal characters, and refuse by name what the dialect cannot hold) |
| `onParameter(name, value)` | per `PARAM`; `onSpindleSpeed` follows the `SpindleSpeed` one |
| `onToolChange(number, name)` | per `TOOL` |
| `onSection` / `onSectionEnd` | per operation span (preamble bookends) |
| `onCommand(name)` | before every motion/cycle; returning literal `false` swallows the record — counted, never silent; a swallowed move leaves the engine position at the last written point, a swallowed cycle still starts the next chain at the hole (X, Y, R), and the app and the `post` CLI refuse the incomplete program (the CLI writes it only with `--allow-swallowed`), #7820 |
| `onRapid` / `onLinear` / `onCircular` / `onPlunge` | the motion kinds (`onPlunge` only if defined, else `onLinear`) |
| `onCycle` → `onCyclePoint` → `onDwell(s)` → `onCycleEnd` | per canned cycle |
| `onComment(text)` | per `WARN` (the PRELUDE default echoes it verbatim) |
| `onRadiusCompensation(side)` | per `COMP` (M13.11): `"left"` / `"right"` engage G41 / G42 on the NEXT motion record (a straight lead at least a radius long, by the generator's law; `properties.CompensationRadius` is the register's radius), `"off"` cancels (G40) on the next one. The records between are the PART contour - or, when `properties.CompensationType` is `"wear"` (#38), the cutter-centre path with the register holding only the wear delta - so a post that cannot write the words must `message()` a refusal — the engine refuses a script that lacks the hook outright |
| `onPlasma` / `onTorchOn` / `onTorchOff` | per `PLASMA` header / `TORCH ON` / `TORCH OFF` (#671): a plasma section's kerf and stated heights (`PlasmaKerf`, `PierceHeight`, ... - absent = the controller's AutoFS), then the torch struck before the next motion record and put out after the previous. The engine refuses a script lacking either torch hook when a header arrives, and keeps the torch law (no torch without a header, no ON while lit, no rapid while lit, nothing left lit) - only `tormach-plasma.cps` defines them |
| `onJetOn` / `onJetOff` | per `JET ON` / `JET OFF` (#1882): the jet opened before the next motion record and closed after the previous, under the section's `WATERJET` header (`WaterjetAbrasive`, `PierceDwell`, `ValveLagDwell` - a dwell is absent when unstated). The engine refuses a script lacking either jet hook when a header arrives, and keeps the jet law (no jet without a header, no ON while open, no rapid while open, nothing left open). It shares no state with the torch law - only `waterjet-iso.cps` defines them |
| `onThreadCycle` / `onThreadCycleEnd` | per `THREAD` / `THREAD END` (issue #34): a threading cycle's numbers bracket its explicit passes; a script that writes the cycle (G76) skips the passes itself, one that does not define the hooks posts them. `postOptions` (global) carries the document's post options plus resolved `declaredOptions` |
| `onClose` | once, after all records (retract + `%`-end here) |

### Declared options (`declaredOptions`) and `programTools` (#258)

A script may define a top-level `declaredOptions` map so the host renders typed per-post properties and validates CLI / MCP / script overrides by name and range. Each entry declares `type` (`"boolean"`, `"integer"`, `"number"`, `"string"`, `"enum"`), required matching `default`, optional `title`, `description`, `group`, bounds (`min`/`max`), and non-empty `choices` (`string` or `{ id, title }`) for `"enum"`. Built-in host keys (`Units`, `Threading`, `Smoothing`, `EndUnits`, `Explain`, `BetweenSetups`) are reserved. Defaults must preserve existing golden output byte-for-byte. Before `onOpen`, the engine also publishes `programTools`, an array of `{ number, name, diameter, kind }` for tools in the stream, so header tool-list comments can summarize every tool up front.

### Sheet-cutting seams (#1882)

- `lineEnding = "lf"` (the default) or `"crlf"`: the end of each program
  line. The engine reads it when it writes the program, after `onClose`,
  so `onOpen` may set it from a declared option. Any other value is
  refused by name.
- `linearizeArcs = true` writes every arc record as straight chords
  through `onLinear` (for a control without G2/G3), at the sagitta
  `chordTolerance` (mm, 0.01 when unstated; a value that is not a
  positive number is refused by name). The engine reads both after
  `onOpen`. The chords are `cl::Move::segments3`; the last one ends on
  the arc's own end point, and every chord line maps to the arc record.
- `programBounds` (global, before `onOpen`): the XY box of every cutting
  record (feeds, plunges, arcs at the quarter points they pass, cycle
  centres) as `{minX, maxX, minY, maxY}` in mm, or `null` when nothing
  is cut. Rapids do not count.
- `programOffsets` (global, before `onOpen`, #4076): one entry for each
  section of the stream, `"control"` or `"wear"` when a `COMP` record
  engages that compensation in it, else `""`. A note that is written
  before the `COMP` record arrives reads it (`sodick-ln2w.cps`).
- `machine.travel`: the linear axes' stated strokes, `{X, Y, Z}`, each
  `[min, max]` in mm or `null` when the machine file states none.
- `machine.linearFeeds` (#8076): the `max_normal_speed` of each linear
  axis, `{X, Y, Z}` in mm/min, `null` when unstated
  (`machine.feedRateMax` is the fastest of them).
- `programTurnsInCut` (global, before `onOpen`, #8076): `true` when a
  feed of a `simultaneous 5-axis` section changes A, B or C, for a
  header note (`grbl.cps`, `fluidnc.cps`).

Output is only what `writeln`/`write`/`writeBlock` push into `OUT`;
`message(s)` is a COUNTED WARNING, not text — in-app it blocks the
write (the gate), so the released program never carries one.

## The laws every post states

- **Determinism.** No `Date`, no randomness, no path-dependent state
  beyond the record stream — the same input posts byte-identical text
  (goldens depend on it, `the_dialects_actually_differ` and
  `every_builtin_posts_every_golden_byte_exact` enforce the shape).
- **The machine is truth.** Read `machine.spindleMax` (refuse rpm above
  it by name), `machine.coolants` (the program's coolant word is the
  machine's own first-Flood `mCode`, or stay silent; M9 is the fixed
  stop pair, so no pump-off pair is written; a section's `PARAM Coolant`
  - `off`, `mist`,
  `through-tool`, flood when unstated (#112) - picks the machine's
  entry of that family instead, refused by `message()` when the
  machine states no code for it; the ask resets to flood at section
  end; a flood ask on a machine whose list states only other kinds is
  refused the same way, and every coolant refusal names the section's
  `OperationName` (#150); a coolant code the control's manual gives
  another function to is refused by name and posted nowhere, because a
  saved project carries its own copy of the machine and keeps the old
  words (#7292, `doosan-dnm.cps` coolantRefusal); names compare
  case-blind, spaces and
  underscores read as hyphens; a section's `PARAM AfterOperation` -
  `optional-stop`, `stop`, `home` (#110) - is written after its
  spindle stop in the dialect's own words, a home the dialect cannot
  trust is refused by `message()` naming the operation, and the ask
  resets there too; a script that writes it declares
  `afterModes = true`, and the engine refuses any stop or home ask,
  by operation name, for a script that does not), `machine.rtcp` and `machine.rotaries` (RTCP may be
  OUTPUT only when `rtcp === true`; a tilted record on a non-RTCP
  machine is a `message()` refusal — never a reinterpretation), and
  the rate ceilings for anything you pace.
- **Z goes up before a later tool change's G49 (#4341).** A
  Fanuc-family control can move Z on a `G49` block with no axis word.
  A preamble of a section after the first that writes `G49` and `T M6`
  lifts Z first, by the post's own retract method, unless a Go home or
  a setup-change stop already lifted it. A `G43.4` that is still armed
  is cancelled before that lift. Mazak, Fanuc and Doosan DNM do this
  (`crates/post/tests/script_wcs/setup_change/tool_change_retract.rs`);
  Haas does it too (#4372,
  `crates/post/tests/script_wcs/setup_change/retract_before_g49.rs`).
  Tormach and LinuxCNC are not affected: a `G49` block makes no motion on
  LinuxCNC, and both lift Z with `G53` before `T M6`
  (`docs/decisions/4372-retract-before-g49.md`).
- **Up is the machine's word.** A retract in machine coordinates
  (`G53 G0 Z..`) reads `machine.safeRetractZ` (#495); machine Z0 is the
  top of travel only by convention (Tormach's), and a machine homed
  with Z0 at the bottom would rapid down into the part. Unstated and
  not a known-convention machine is a `message()` refusal by name
  (`sinumerik.cps`, #503: no name is a known convention there - only
  "no machine at all" keeps the old `G53 Z0`). A dialect whose machines
  often run unhomed (`grblhal.cps`, #710: with `$22=0` machine Z0 is the
  power-on height) reads an unstated `safe_retract` as "not homed" and
  lifts in the work offset to the section's `ClearancePlane` instead,
  refused by name when that height is unknown or not above `StockZTop`.
  `linuxcnc.cps` (#2303) has no known convention at all: its default
  G53 retract refuses an unstated `safe_retract` (no machine included),
  and its `retractMode` option offers G28 / G30 (Z only) or none instead.
- **A length word carries its decimal point (#1836).** A Fanuc-family
  control with parameter 3401#0 DPI=0 reads a word with no point in least
  increments (`Z14` is 0.014 mm). The Fanuc, Fanuc Lathe, Haas, Mazak and
  Doosan posts write every length, angle, lead and feed-per-rev word with
  its point (`Z14.`); only the words the control documents as "no decimal
  point" (lathe G76 P Q, G83 Q) stay in whole least increments.
  The Haas post writes each feed-per-minute word with its point too
  (#3681, `F600.`): Haas Setting 77 (Scale Integer F) scales an F with no
  point, and at its default an mm control reads `F600` as 0.6 mm/min.
- **Refuse, never lie.** A record you cannot honor in this dialect
  gets a counted `message()` naming why (Fanuc's `tilt()` returns null
  after one refusal per program — a per-line refusal is noise, a
  silent skip is the silent wrong answer).
- **World coordinates, origin-relative.** The stream speaks WORLD mm;
  programs are written from the work offset. Subtract
  `OriginX/Y/Z` (PARAMs, 0 for legacy `.cl`) from every position word;
  NEVER from increments (`I/J`, cycle `Q`) — a shared translation
  cancels there.
- **Preamble completeness.** A posted program without an offset, a
  tool, or a spindle is not a posted program: close the preamble over
  everything the first raw motion line needs (`startPreamble`
  pattern), and serve legacy streams that carry no `SECTION` by
  firing it from the first motion too.
- **The first traverse states its height (#1614).** After a tool
  change (or a G30, or at the program's start) the top of Z travel
  is not proof of clearance: a long tool on a high work offset can
  stand below the part there. `tormach.cps` writes `G0 Z<ClearancePlane>`
  (else the RetractPlane) before the first X/Y move, so a setup that
  cannot clear is stopped by the control's Z limit instead of rapiding
  through the part; a stream stating neither plane is refused by name,
  and the refused move (with every later one while X/Y stay unknown) is
  not written. `haas.cps` (#5201), on a machine that states its safe Z,
  lifts there with `G53 G0 Z` first, moves X/Y at that height, then
  writes the plane: a Haas tool change itself ends at machine Z zero at
  whatever X/Y the last operation left (96-8000 rev V, Tool Functions),
  so the setup must clear each tool there already, and a Z drop at that
  unknown X/Y lands on any steel the job does not model. A machine that
  states no safe Z keeps the order above.
- **A cycle states its feed; a cut needs a turning spindle (#1357).**
  A canned cycle whose `FeedRate` is missing or not positive is a
  `message()` refusal by name ("canned cycle G73 has no feed rate"),
  never a G7x/G8x with no F that drills at the last modal feed or
  alarms on zero. `tormach.cps` also refuses a feed, arc or cycle with
  the spindle stopped (no `S.. M3` since the last `M5`); a touch
  probe's 0 rpm section is exempt, and spindleless dialects (plasma,
  wire, sinker) never apply it.
- **Modal discipline.** G43.4 / retract modes once per program
  or per arm; tool change resets the arm and the angle memory
  (stage D). The cycle group suppresses its expanded chain — one
  cycle block per hole, bare X Y continuations when the signature is
  unchanged, `G80` before any cycle-signature change or section end.
  **The hop law (#994):** the chain a cycle replaces is only what
  stays on its hole (its XY, at or below R). Each hole returns to R
  (`G99` in the block; a dialect with no return word is read with the
  tool seated on R, so either return mode lands there), and the first
  rapid leaving the hole - the hop, the traverse, the exit - ends the
  group with `G80` and posts as the stream says. The program never
  moves between holes lower than the verified path, and a cut that
  leaves the hole inside a group is refused by name
  (`crates/post/tests/script_cycles/cycle_hop.rs` reads every cycle post back).
  A cycle read away from its hole with no rapid to it (two cycle
  records back to back, or a cycle straight after probing) is seated
  at the section's own `RetractPlane`: up to it, over the hole, down
  to R. A section that states no `RetractPlane` is refused by name
  (#1028). Probe moves seat the next cycle like any other motion.
  A dialect whose documented cycles this post was not specced from
  (Heidenhain DIN/ISO: G200-G209 with Q parameters, #50; TinyG, which
  has no canned cycles at all) posts the
  expanded chain as plain moves instead and refuses what plain moves
  cannot do (tapping) - never a cycle word the manual does not list.
  The arc plane (M11.2 A) is modal too: `CircularPlane` XY/XZ/YZ maps
  to G17/G18/G19, written only on change (an XY-only program writes
  nothing new), with the plane's own center words (`IJKIncrement`
  carries I J / I K / J K) - and G17 comes back before any canned
  cycle and at section end. A dialect that cannot state a plane
  without touching the tool axis (Heidenhain DIN/ISO) posts the arc
  as its chord fan instead - never a word it would misread.
- **Legacy tolerance.** It must run on a `.cl`-only stream: guard
  absent properties (`has(properties.A)` is the tilt test), default
  everything, and let the modal feed stand where `FeedRate` is null.

## The shipped five, and what actually differs

Fanuc (entry 0 — the default, goldens at `crates/app/tests/golden/nc/`),
Haas, Siemens 840D, Heidenhain (DIN/ISO mode), Mazak, Tormach PathPilot,
and the lathe posts Fanuc Lathe and Tormach PathPilot Lathe (#612:
LinuxCNC G7 / G33 / one-block G76, drilling as plain moves) — each
addressed BY NAME through `BUILTINS` in `crates/app/src/posting.rs`;
their dialect goldens ride under `nc/<dialect>/`. The knobs that
legitimately differ: header delimiters (`%` vs `;` vs bare), the `O`
word, spindle words (`S.. M3` vs Heidenhain's own `M3` block), tool-change words
(`T.. M6`, +`D..` on Sinumerik), and whether a G98 retract word
exists to write at all (DIN families retract to R by documented
default — inventing a word is the same lying as omitting one).

The `control` option in `haas.cps` defaults to `machine` (#5083).
The post reads the machine's `controller.haas_control` value and uses
NGC when the machine omits it. Explicit `ngc` and `classic` selections
override the machine default. Classic always writes the O word, writes
no G187 and refuses each positive smoothing tolerance with a counted
warning that names the operation and the bound. It refuses the coolant
codes M7 and M73 by name. Its pins and golden are in
`crates/post/tests/script_dialects/haas_classic_control.rs`; the sources
and the unconfirmed facts are in
`docs/decisions/5083-haas-classic-control.md`.

## The plasma post

`tormach-plasma.cps` (#671, "Tormach PathPilot Plasma") is the one
`posting::PLASMA_POSTS` entry: it serves a plasma table only, and no
milling post serves one. It writes XY only - the control owns Z (G15
probe, G16 pierce, THC) - and refuses by name every op that carries
no `PLASMA` header, any rpm, coolant, rotary, cycle or Z cutting move,
and any machine not declared `kind: plasma` (`machine.kind`). Its
goldens ride under `nc/tormach-plasma/` (`plasma_post.rs`), not the
milling matrix.

## The waterjet post

`waterjet-iso.cps` (#1882, "Generic ISO abrasive waterjet") serves a
waterjet table only (`serves = ["waterjet"]`, `machine.kind`). It is not
a registry entry yet: the app offers it with the Waterjet operation that
writes the `WATERJET` records (#1883). It writes XY only (a waterjet
machine states X and Y), opens the water with a declared M number,
dwells the valve lag (`G4`), starts the abrasive, dwells the pierce,
cuts, then stops the abrasive before the water. The M numbers, the G4
word form, G2/G3 or chords, and LF or CR LF are declared options; the
default M numbers are placeholders. It refuses by name every op with no
`WATERJET` header, any rpm (S, G95) or surface speed (G96), coolant,
rotary, cycle or Z cutting move, a cut outside the stated
`machine.travel`, and any machine not declared `kind: waterjet`. Its
goldens ride under `crates/post/tests/golden/waterjet/`
(`waterjet_iso_post.rs`); the decision record is
`docs/decisions/1882-waterjet-post.md`.

## Cut numbers and partial programs (sheet posts)

`tormach-plasma.cps` and `waterjet-iso.cps` number each cut (#4589).
A cut is one torch or jet span. Its contour note is `(CUT <n> - C<id>
<ROLE> ...)`: `<n>` counts from 1 through the whole program, so it
stays unique when a program has more than one operation. The same
stream always gives the same numbers.

Three declared options post a program again after a failed cut:

- `resumeFrom` (a whole number): the cuts before it write no block.
- `skipCuts` (numbers and ranges, `2,5-7`): the named cuts write no
  block.
- `confirmSkips` (true / false): the user states that each cut in
  `skipCuts` is cut through.

A partial program keeps the whole preamble of the program and of each
section (unit, modal state, work offset, tool setup). It says `(PARTIAL
PROGRAM - ...)` after the title, and each skipped cut keeps its note
with `- SKIPPED AS ALREADY CUT`. A skipped cut writes no pierce, no
motion and no rapid to its pierce point. The law is the shared prelude
helper `crates/post/src/post/cut_resume.rs` (`cutResumeNew`,
`cutResumeHeader`, `cutResumeNext`, `cutResumeAhead`,
`cutResumeSection`, `cutResumeEnd`), which another sheet dialect can
call; the words stay in the post. The refusals, each by name:

- a cut in `skipCuts` whose enclosing contour is still cut, without
  `confirmSkips` (the plasma record states the parent contour; the
  waterjet record does not, so a skipped inner contour and a later
  outer contour of the same operation are refused);
- a `resumeFrom` or a `skipCuts` number larger than the number of cuts;
- a malformed `resumeFrom` or `skipCuts`;
- a program in which each cut is skipped;
- a Center Punch mark in the Tormach plasma post when `resumeFrom` is
  greater than 1 or `skipCuts` names a cut. This applies to the torch and
  the marking head. The post cannot tell if material remains under the
  mark. Suppress the Center Punch operation to post the partial program,
  or post the full program.

A restart in the middle of a contour (a new pierce with its own
lead-in) is not written by these posts. The decision record is
`docs/decisions/4589-sheet-cut-recovery.md`.

## The wire EDM posts

`posting::WIRE_POSTS` has four entries. `wire-iso.cps` (#533, "Generic
ISO Wire EDM") is the first entry and the default: it serves `kind: wire_edm` machines only
(`machine.kind`) and declares `wireEdm = true` - the engine refuses a
wire section (`PARAM EdmCondition`) through any script without it. It
writes only RS-274 / ISO 6983 motion and program words; every EDM code
(condition select, compensation cancel, AWT thread / cut, wire-tip
disposal) is the machine's `edm.codes` text (`machine.edm.codes`, #290
D5). AWT requires thread and cut codes. Tip disposal is optional (#4352).
The post repeats absolute mode on its own block before a fourth consecutive
executable block with an M code and no G code. The path is the wire-centre
path, so compensation is cancelled, never engaged. Its golden rides
under `nc/wire-iso/` (`wire_post.rs`); the decision record is
`docs/decisions/533-wire-iso-post.md`.

`sodick-wire.cps` (#617, "Sodick Wire EDM (Mark 21)") is the second
`WIRE_POSTS` entry, never the default. Its words are Sodick's own, from
the 1998 "Wire EDM Machine Operation" manual (Mark 21 / EX21 control):
`T91` / `T90` thread and cut the wire (`edm.awt`), the operation's
condition id is the `C` word itself (C and three digits, else refused;
the header and each section tell the operator it must exist in the
control's condition table), `G40` rides the `G00` to the threading point, a coordinate always carries its decimal point,
`M02` ends. It reads no `edm.codes`. It writes a vertical 2-axis cut
only: taper, 4-axis, a missing G54-G59 and an arc as the first cut are
refused by name; G92 and G41 / G42 are never written. The machine's
`edm.flushing` / `edm.tank` (#1499), when stated, post T84 / T85 and
T94 / T89 after each threading, before the C word (the manual's Program
Example 1 order); unstated, nothing is written and the header says so.
The tank fill / drain, flushing pump and wire-drive T codes are never
written. Skim passes (#2649, from Sodick's 2012 LN1W / LN2W training
manual) post on their own C words: each skim's C word is written after
the previous pass's return to the threading point and before the skim's
first move, with the wire left threaded (one T91, one T90). A skim
condition id that is not a C word is refused by name. The boolean
option `approachCondition` (default off) cuts the first approach move
on `C000` (the manual's "Approach" row) and then selects the
operation's C word. It was not run on a control; what is unconfirmed is
in `docs/decisions/617-sodick-wire-post.md` and
`docs/decisions/2649-sodick-ln-pass-structure.md`. Its goldens ride
under `nc/sodick-wire/` (`sodick_wire_post.rs`, `sodick_wire_passes.rs`).

An open run's skims (#3216 over #538) rethread: the wire is cut at each
pass's run-out, the travel between passes carries no wire, and each pass
is threaded anew at its own run-in in the air; a closed cut's skims keep
one threading, as before. The Sodick post refuses an open run's skims by
name at its rapid guard instead of writing a structure its manual does
not state.

`g-edm.cps` (#2700, "G-EDM Wire EDM") is the fourth `WIRE_POSTS` entry,
never the default. It serves G-EDM builds on G-RBLv3 (a Grbl derivative):
Grbl-family words only (`G21` / `G20 G90 G17`, `G0`, `G1`, `G2` / `G3`
with `I J`, `M30`), no `%` fence, no `O` word, no `F` (the gap servo sets
the rate), and no `edm.codes` (the spark power is set at the controller;
the condition id is a comment). It writes one vertical 2-axis wire section
per program and refuses by name taper, 4-axis, any `COMP` record, skims,
`edm.awt`, an offset other than G54, and every stop or home ask. It was not
run on a control; `docs/decisions/2700-g-edm-post.md` lists what is not
confirmed. Its golden rides under `nc/g-edm/` (`g_edm_post.rs`). The shipped template
`G-EDM Wire EDM (template)` (`g-edm.mch`, #2701) names it as its post
(`controller.post`) and states no travel, guide height or condition.

`agie-native.cps` ("Agie Wire EDM (AgieVision)", named in #4000) is the
third `WIRE_POSTS` entry, never the default. It serves one machine: the
AGIECUT Classic 2S (`agiecut-classic-2s.mch`, model `AGIECUT CLASSIC 2S`);
every other machine is refused by name. The `.cps` holds only the
metadata and the option `separationLengthMm` (group "AgieVision
technology"); its `onOpen` refuses a plain one-file post. The desktop
and the CLI write the job through `posting::agie` (`crates/app/src/posting_agie.rs`
and `crates/post/src/agie/`): One program output to a new job directory
of AgieVision ISO, SBR and SBL files with zero working steps. Its
refusals say "The Agie Wire EDM job requires ...". Its old names
"Agie native wire EDM" (#3537) and "Native wire EDM job files" (#4000)
are hidden aliases in `posting::aliases` (`posting_aliases.rs`); no list
shows them. Its job goldens ride under `crates/app/tests/golden/nc/agie-native/`
and `crates/post/tests/golden/agie-setup/`; its `.cps` refusals under
`crates/post/tests/recorded/golden/agie-native/`. The user guide is
`docs/user-guide/agie-wire-edm.md`.

`sodick-ln2w.cps` (#4045, "Sodick Wire EDM (LN2W)") is the fifth
`WIRE_POSTS` entry, never the default of the kind; `sodick-aq600l.mch`
names it as its post. It is a file of its own beside `sodick-wire.cps`
(the engine has no include; the Mark 21 file is not changed). It writes
each cut in the order that the owner of an AQ600L gave: `G00 X Y U0. V0.`
(one line), `Z0.`, `T91`, `T84` / `T85`, `T94` / `T89`, the `C` word, then
`G01`. It writes no `G20` / `G21` (the control alarms on `G21`) and
declares `programUnits = "mm"`. A constant taper posts as the owner's
4-axis form (#4075): `TP` / `TN` (the cut's bottom and top above the
worktable; the post option `partBottomAboveTable` is the `TP` of the
program's first tapered cut, a later tapered cut gets `TP` = the option +
(its `WireBottom` - the first `WireBottom`), the section note names the
work Z of each `TP`, a `TP` below the worktable is refused, and an
unstated option refuses the taper), `G74`, `G01 X Y U V` on every cut (X Y
on the part's bottom, U V top minus bottom, moved from the guide planes
by the stream's `WireGuideLower` / `WireGuideUpper` / `WireBottom` /
`WireTop`), `G75` before `T90`. It refuses by name the angle form
(`G51` / `G52` `A`, `G50`: corner motion not confirmed), a two-profile
4-axis cut, an arc in a taper, the control's wire offset in a taper and
a taper from a second setup.
A `COMP` record ("control" or "wear") posts the control's wire offset
(#4076, the owner's statements): `G41` / `G42 Hnnn` on its own line
after the pass's C word and before the lead-in, H the pass number from
`H001`, and `G40` in the block of the lead-out `G01`. No `G29` is
written. The law is the shared prelude helper
`crates/post/src/post/wire_offset.rs` (`wireOffsetNew`,
`wireOffsetRecord`, `wireOffsetMove`, `wireOffsetEnd`), which another
wire dialect can call; the words stay in the post. The refusals, each by
name:
- a lead-in or a lead-out that is an arc, has no length or is shorter
  than the offset radius;
- a change of side while the offset is on;
- a section that ends with the offset on;
- a first offset pass on a condition other than `C001` (`C001` goes
  with `H001`);
- the `C000` approach option together with an offset;
- a pass above `H999`.

The header and the section notes read `programOffsets` (the engine sets
it before `onOpen`), so an offset program does not say "NO WIRE OFFSET"
and a section on the control's offset does not say that the kerf is in
the path. A program without a `COMP` record is byte-identical to the
wire-centre form. The post was
not run on a control in this form;
`docs/decisions/4045-sodick-ln2w-dialect.md` lists what is confirmed and
what is inferred, and `docs/decisions/4076-ln2w-wire-offset.md` is the
decision record of the offset. Its goldens ride under `nc/sodick-ln2w/`
(`crates/app/tests/wire_post/sodick_aq600l.rs`); its synthetic-stream
pins are in `crates/post/tests/script_goldens/sodick_ln2w/pins.rs` and, for the offset,
`crates/post/tests/script_goldens/sodick_ln2w/offset.rs` (test binary
`script_goldens`, module `script_sodick_ln2w`).

`brother-hs-wire.cps` (#7518, "Brother HS Wire EDM") is the sixth
`WIRE_POSTS` entry, never the default; `brother-hs70a.mch` names it as its
post. Its words are Brother's, from the HS-70A operation manual, the HS-50A
maintenance manual's alarm list and the HS-300 user's guide: `%`, an `O`
line, `G21` / `G20 G90`, `G92 X Y` at the first start point (the operator
stands the wire there), an `M00` stop to thread and load the condition,
`G40`, the cut with no `F`, an `M00` stop to cut the wire, `M02`. It reads
no `edm.codes`. Each word that no manual confirms for the HS-70A is a
declared option (`numberFormat`, `startPoint`, `unitWord`, `programNumber`,
`conditionCall`, `lineEnding`). It refuses by name taper, 4-axis, a leaning
move, a trip home, a block over 128 characters and a block with two M
codes. It was not run on a control; `docs/decisions/7518-brother-hs-wire-post.md`
lists the sources and `docs/user-guide/brother-hs70a-first-test.md` the
first test and the open questions. Its goldens ride under
`nc/brother-hs-wire/` (`crates/app/tests/brother_hs_wire_post.rs`).

## Adding a post to the app

1. Write the `.cps` here (copy `mazak.cps` as the structural skeleton
   — it is the shortest honest path), with its provenance header.
2. Register it: one `("<Name>", include_str!(...))` line in `BUILTINS`
   (`crates/app/src/posting.rs`). Entry 0 stays Fanuc forever; the
   picker lists by name automatically after that.
3. Produce its goldens (`crates/app/tests/golden/nc/<name>/`) and add
   the dialect to `conformance.rs`'s list — its
   `every_builtin_posts_every_golden_byte_exact` runs over every
   `BUILTINS` entry, so an unregistered/unpinned post fails the suite,
   not the shop.
4. Gate: `cargo test -p camcraft-app --test conformance --test
   fanuc_post --test posting`, plus a CLI smoke —
   `post.exe --machine ../machines/vmc.mch <name>.cps <file>.cnc out.nc`
   against a committed golden `.cl` (every golden is a legal input).

A USER post needs none of that: `SelectPost` → *Load post script…*
mounts any `.cps` by path; unreadable or unparsable refuses by name —
the same law `Script::load`'s clean refusal gives the CLI.
