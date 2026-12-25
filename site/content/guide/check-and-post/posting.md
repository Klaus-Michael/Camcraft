+++
title = "Posting"
description = "Writing the NC program, and what is checked first."
weight = 2
aliases = ["guide/posting/"]
+++

Posting turns the document's operations into an NC program for one
machine controller. Click {{ <icon name="act-post" /> }} **Post** (Ctrl+P, Cmd+P on macOS), choose where to save the
program, and CamCraft checks the program, writes it, and opens it in the
G-code viewer.

## Post processors

The post is chosen on the **Post** page: a setup can pick its own, and a
setup that picks none uses the document's. Select a post for your machine
kind and control. The scripts below are in `assets/posts/`; machine
filenames are in `assets/machines/`.
A machine template is a starting point, not proof of the installed control
or machine configuration. Check its travel, tools and clearance before use.

| Post choice | Script | Control | Supplied machine files |
|---|---|---|---|
| Fanuc | `fanuc.cps` | Fanuc milling | No control-specific file; generic `vmc.mch` and `3axis-vmc.mch` templates |
| Haas | `haas.cps` | Haas milling | `haas-vf2.mch`, `haas-vf2-hrt210.mch`, `haas-vf2ss.mch`, `haas-vf2ssyt.mch`, `haas-mini-mill.mch`, `haas-dt1.mch`, `haas-dm1.mch`, `haas-vf7-classic.mch` |
| Siemens 840D | `sinumerik.cps` | Siemens Sinumerik 840D | None dedicated |
| Siemens 810M | `sinumerik-810m.cps` | Siemens Sinumerik 810M / WinNC 810M | `emco-vmc-200.mch` (EMCO VMC-200) |
| Heidenhain | `heidenhain.cps` | Heidenhain TNC DIN/ISO | None dedicated |
| Mazak | `mazak.cps` | Mazak ISO milling | None dedicated |
| Tormach PathPilot | `tormach.cps` | PathPilot milling | `tormach-770mx.mch`, `tormach-770mx-ml.mch`, `tormach-770mx-microarc4.mch`, `tormach-770mx-microarc4-right.mch`, `tormach-770m.mch`, `tormach-770m-plus.mch`, `tormach-1100mx.mch`, `tormach-1100m.mch`, `tormach-1100m-plus.mch`, `tormach-1500mx.mch`, `tormach-pcnc440.mch`, `tormach-24r.mch`, `tormach-xstech.mch`, `tormach-xstech-pro.mch` |
| grblHAL | `grblhal.cps` | grblHAL | `grblhal-3axis.mch`, `grblhal-4axis.mch`, `sienci-altmill-2x4.mch`, `sienci-altmill-4x4.mch`, `sienci-altmill-4x8.mch` |
| TinyG | `tinyg.cps` | Synthetos TinyG | `tinyg-3axis.mch` |
| LinuxCNC | `linuxcnc.cps` | LinuxCNC RS274NGC | `linuxcnc-3axis.mch`, `linuxcnc-4axis.mch` |
| Grbl 1.1 | `grbl.cps` | Grbl 1.1 | `grbl-3axis.mch`, `grbl-4axis.mch` (needs a Grbl build with an A axis; not verified on a machine) |
| FluidNC | `fluidnc.cps` | FluidNC; not verified on a machine | `fluidnc-3040.mch` (typical 3040 router values; confirm them for your machine), `fluidnc-4axis.mch` (an A axis; an example to fill in) |
| Grbl 1.1 Laser | `grbl-laser.cps` | Grbl 1.1 laser mode; not verified on a control | `grbl-laser.mch` |
| Doosan DNM | `doosan-dnm.cps` | Fanuc 0i/31i-M on Doosan DNM | `doosan-dnm-3axis.mch`, `doosan-dnm.mch` |
| Makera Carvera | `carvera.cps` | Makera Carvera | `makera-carvera.mch`, `makera-carvera-air.mch`, `makera-z1.mch`, `makera-z1-pro.mch` |
| Mach4 | `mach4.cps` | Mach4 Mill | None dedicated |
| RichAuto DSP A11 | `richauto.cps` | RichAuto DSP A11 router | None dedicated |
| Mach3 | `mach3.cps` | Mach3 Mill | Mach3-era templates: `tormach-pcnc770.mch`, `tormach-pcnc770-s3.mch`, `tormach-pcnc1100-s1.mch`, `tormach-pcnc1100-s2.mch`, `tormach-pcnc1100-s3.mch`; select the post manually and check the installed control |
| Centroid CNC12 Mill | `centroid-mill.cps` | Centroid CNC12 / Acorn 3-axis mill (state: drafted; not verified on a machine) | None dedicated; generic `3axis-vmc.mch` template |
| Heidenhain Klartext | `heidenhain-klartext.cps` | iTNC 530, each NC software release that the dialect table knows, from 340422 (the Picomax has 340490-03), and TNC 640 (NC 34059x) on a manual tool change machine; an unknown release is refused | `fehlmann-picomax55.mch` |
| Fanuc Lathe | `fanuc-lathe.cps` | Fanuc turning | No control-specific file; generic `lathe.mch` template |
| Haas Lathe | `haas-lathe.cps` | Haas turning (`classic` and `ngc` variants; drafted, air cut required) | No control-specific file; generic `lathe.mch` template |
| Tormach PathPilot Lathe | `tormach-lathe.cps` | PathPilot turning | `tormach-8l.mch`, `tormach-15l-slant-pro.mch`, `tormach-15lx-slant-pro.mch` |
| Siemens Sinumerik Lathe | `sinumerik-lathe.cps` | Siemens Sinumerik 808D and 801T turning, Siemens mode (drafted; not verified on a machine) | None dedicated; generic `lathe.mch` template |
| Centroid CNC12 Lathe | `centroid-lathe.cps` | Centroid CNC12 / Acorn 2-axis turning (state: drafted; not verified on a machine) | None dedicated; generic `lathe.mch` template |
| Doosan Puma Lathe | `doosan-puma-lathe.cps` | Doosan / DN Solutions Puma turning (FANUC system A, 2-axis X/Z single turret, main spindle); drafted | None dedicated; state all required machine properties before posting |
| Tormach PathPilot Plasma | `tormach-plasma.cps` | PathPilot plasma | `tormach-1300pl.mch` |
| Generic ISO Wire EDM | `wire-iso.cps` | Generic RS-274 motion; EDM words from machine codes | No control-specific pairing; fill the wire machine's EDM code templates |
| Sodick Wire EDM (Mark 21) | `sodick-wire.cps` | Sodick Mark 21 / EX21, vertical 2-axis work | `sodick-alc400g.mch`; select the post manually and replace example technology values |
| Sodick Wire EDM (LN2W) | `sodick-ln2w.cps` | Sodick LN2W (AQ400L / AQ600L), vertical 2-axis work; millimetres only | `sodick-aq600l.mch` (its default post); replace example technology values |
| Agie Wire EDM (AgieVision) | `agie-native.cps` | AgieVision ISO, SBR and SBL job files for the AGIECUT Classic 2S | `agiecut-classic-2s.mch` template; select the post manually |
| G-EDM Wire EDM | `g-edm.cps` | G-EDM G-RBLv3, 2-axis wire | None dedicated |
| Brother HS Wire EDM | `brother-hs-wire.cps` | Brother HS series (written for the HS-70A), vertical 2-axis work; not verified on a control | `brother-hs70a.mch` (its default post); enter the travels and replace the example conditions |
| Sinker EDM (ISO) | `sinker-iso.cps` | Generic ISO-style sinker; EDM words from machine codes | `sinker-edm.mch` template; fill its EDM code templates |
| Load by file | `waterjet-iso.cps` | Generic ISO abrasive waterjet | None dedicated; not a built-in picker entry, and CamCraft refuses waterjet posting |

The generic `tilthead.mch` and `millturn.mch` templates do not name a
control-specific post. The `ooznest-workbee-1000x1500.mch` file describes
an Estlcam machine, but CamCraft supplies no Estlcam post. A machine file
alone does not establish that a compatible post exists.

A post is a `.cps` script, so you can load your own with **Load post (.cps)**.

**Agie Wire EDM job:** choose **One program** and write to a new job
directory. The job includes nominal ISO geometry, a resource manifest and
a setup script with zero erosion steps. See
[Agie Wire EDM (AgieVision)](@/guide/operations/operations-edm.md#agie-wire-edm-agievision)
for supported cuts, separation settings and the checks to make on the
control.

To write or debug a script, see the [Post-processor API](@/guide/reference/post-processors.md).

The Post dialog opens where this document last posted, or beside the saved
project with the project's name and the `.nc` extension. It is a window
with a title bar, a close button and a footer with **Post…**, **Cancel**
and **Apply**. When the post cannot run, the reason stands at the left of
that footer. Enter belongs to the text fields and never presses **Post…**
or **Apply**; Esc and the close button act as **Cancel**.

If you edit the post script while the dialog is open and its settings
change, the next press of **Post…** or **Apply** writes nothing. The dialog
loads the settings again and names the ones that changed. Your own choices
in the dialog stay. Check the values, then press again.

The post runs its checks in the background: a card at the bottom of the view shows the file name, the time, **Cancel post**, the step in work (for example "checking stock, operation 3 of 12") and a progress bar. Nothing is written until all checks have passed. **Cancel post** stops the work and writes nothing, and a file from an earlier post stays. If you change the document while the post runs, nothing is written: press **Post…** again. A second post stops the first one and waits until it has ended.

The scope label at the top right of the Post dialog names the selected
post and, when applicable, its setup. **Hover** over that label to see
the full built-in post script path. A custom post already shows its file
path in the label. Check this path when two scripts have similar names.

### Controller details

- **Centroid CNC12 / Acorn (mill and lathe):** both `centroid-mill.cps` and
  `centroid-lathe.cps` are in state **drafted**. A user with a Centroid CNC12
  or Acorn machine runs an air cut above the stock and files a machine support
  report. The state changes to **supported** only after that report.
- **Tormach milling:** consecutive sections that use the same loaded tool
  skip the repeated G30/M6. Tool compensation and safe clearance still
  apply. A separate program starts without a known loaded tool.
- **Tormach lathe:** after G30, the first point is approached one axis at
  a time. Before G30, the tool leaves the stock in X, then Z. Missing
  stock or clearance information is refused. Set and check the control's
  stored G30 position before running the program.
- **Haas lathe (classic and NGC):** one post (`haas-lathe.cps`) serves both
  the classic Haas lathe control (`control: "classic"`) and the Next
  Generation Control (`control: "ngc"`). Each section writes a safe start
  line (`G00 G18 G20/G21 G40 G80 G99`, plus `G172` on NGC). Every length,
  feed, arc and dwell word carries a decimal point; `G76 A`, `G76 P` and
  thread start angle `Q` stay integers. At most one M code appears per
  block, and `M89` cancels high-pressure coolant before any turret index.
  Live tooling, C-axis, Y-axis and secondary spindle work are refused.

  | Control variant | Post script | Status | Notes |
  |---|---|---|---|
  | Haas Lathe Classic | `haas-lathe.cps` (`control: "classic"`) | drafted | No `G172`; `G154 P1`-`P99` requires software v5.02+ option; full-circle single-block arcs refused |
  | Haas Lathe NGC | `haas-lathe.cps` (`control: "ngc"`) | drafted | Writes `G172` in each safe start line; `G54`-`G59` and `G154 P1`-`P99` enabled |

  A user with the machine must run an air cut and report the result through
  the **Machine support report** form before a row changes from `drafted`
  to `supported`.
- **grblHAL, Carvera and TinyG:** the first XY traverse needs a stated
  clearance or retract plane. A missing plane is refused; the refused
  move is not written, including through the standalone post tool.
- **Wire EDM:** a user post must declare `wireEdm` to serve wire work.
  The generic post uses the machine's EDM code templates. The Sodick
  Mark 21 post supports 2-axis work only and refuses taper, 4-axis work and
  control-side G41/G42 H offsets. The Sodick LN2W post writes a constant
  taper and the control-side wire offset (see
  [Wire and sinker EDM](@/guide/check-and-post/machines.md#wire-and-sinker-edm)).
  Set tank and flushing functions at the control; these posts do not
  program them.
  The wire ISO post refuses a text value for a wire number (an empty text,
  `true` or `0x1A`) by name, where it once posted it as a number. The Sodick
  starter files mark their example values as examples, and the posts warn
  when a program uses them (guide heights: the LN2W post, which writes taper
  U V words; AWT: both posts): replace them with the values of your machine.
- **Fanuc and Doosan DNM:** the Fanuc mill post writes G17 and G94 in
  each section preamble, and the Doosan DNM post writes G94. A control
  left in G18, G19 or G95 then runs the program in the XY plane and in
  mm/min. When the last tilted section ends at zero angles, both posts
  write G49 before the program-end reference return, so G43.4 is not
  active at G28. When the last section leaves any machine-declared rotary
  axis held off zero, both posts cancel tool length (`G49`), retract Z
  (`G91 G28 Z0` then `G90` in G28 mode, or `G53 G00 Z...` in G53 mode),
  and return only the held rotary axes to zero (for example `G00 A0.` or
  `G00 A0. B0.` with no X, Y or Z word). In G28 mode they finish with
  incremental `G91 G28 X0 Y0` before `M30`. On Doosan DNM, when `A`
  returns to zero, the post uses the declared `rotaryUnclamp` and
  `rotaryClamp` codes as needed by the current brake state. With
  `rotaryBrake` enabled and no custom codes, these default to `M11`
  before the move and `M10` after it. An already unclamped axis needs no
  extra unclamp code. If a trailing **Go home**
  already retracted Z and restored `G90`, the post writes only the rotary
  zero return without duplicating `G49` or the retract. Upright programs
  with no rotary held off zero end as before.
- **Doosan DNM:** the header cleans the machine name (no nested
  parentheses, no `%`). A program number outside O0001 to O9999 is refused
  by name; it does not become O9999. With AICC smoothing on, a drilling
  section does not write G5.1 inside a canned-cycle group, and G80 comes
  before G5.1 Q0.
- **Doosan Puma Lathe (drafted):** covers single-turret, two-axis (X/Z)
  Doosan / DN Solutions Puma lathes on a FANUC control in G-code system A
  (main spindle only). The post writes plain ISO code, `%` delimiters,
  O0001 to O7999 program numbers, section safe-start lines, I/K arcs in
  G18, integer `G04 P` dwells, 4- or 5-digit T words after separate
  `G28 U0` / `G28 W0` or `G30 U0` / `G30 W0` blocks, `G50 S` alone before `G96`, optional `P11` on `M03`/`M04`/`M05`,
  one M code per block, `M09` before coolant changes, `G83` drilling,
  `M29` + `G84` + `G80` rigid tapping in `G97`/`G98`, two-block `G76`
  with integer `P`/`Q`/`R` words, `G32`, and multi-start `G92` with `Q`.
  This post is **drafted**: a user with the machine must run an air cut
  and report the result on the **Machine support report** form before the
  status changes to **supported**.
- **Haas:** the safe-start block states G94. The program end restores G90
  before M30. The G53 retract cancels the tool length offset (G49) and
  brings Y home. After each tool change, and at the start of the program,
  a machine file that states its safe Z (every Haas file does) lifts there
  first: `G53 G0 Z0.`, then X and Y at that height, then Z down to the
  clearance height. A file without one goes to the clearance height first.
  A reverse spindle starts with M4. Each coolant option
  stops with its own off code (M89, M84, M74). On a machine with an A
  rotary about X (`haas-vf2-hrt210.mch`), each operation starts with
  `G53 G0 Z0.`, then `G0 A..` on its own line, and is written in the
  turned frame (3+1): WCS Y0 Z0 must lie on the A centerline. The lift is
  G53, never G28, which would cancel the tool length offset. The **Use
  rotary brake codes** option writes M11 before the turn and M10 after it.
  An A that changes inside an operation (a wrapped or Rotary Parallel
  path) is written in G93 inverse time, as on Tormach: each move's time
  is the longer of the tip's path at the feed and the turn at the A
  rate the machine file states. A rapid that turns A is a G93 G1 at the
  machine's linear feed, never a G0. F stays at or under 45000. G94
  comes back before any other motion. With the brake option, M11 comes
  before the first G93 move and M10 after the G94. The **Air test,
  spindle empty** option posts a program for a run with nothing in the
  spindle: no tool change and no G43, M5 before the first move, no
  coolant, and feeds with the spindle stopped are allowed. The program
  header says "AIR TEST - SPINDLE EMPTY AND STOPPED - NOTHING CUTS". A
  stream that changes tools, starts the spindle or holds a canned cycle is
  refused by name.
  **Control generation** defaults to **From machine**. The Haas VF-7
  Classic machine selects Classic automatically. Machines that omit the
  control generation use NGC. An explicit NGC or Classic selection
  overrides the machine default. Classic output always writes the O word
  (`O00001` when the document states no number). It refuses a positive
  smoothing tolerance because the post cannot enforce the bound for the
  selected classic control. It refuses the coolant codes M7 and M73 by name.
  Three options in the **Header & comments** group name the program's
  source in its header, so a later check can post it again and compare:
  **Source project** (`sourceProject`, the project's name, written as
  `SOURCE PROJECT` lines), **Source project sha256** (`sourceSha256`, 64 hex
  digits, written as two `SOURCE SHA256` lines) and **Source post**
  (`sourcePost`, the post, `SOURCE POST` lines). They are empty by
  default and write nothing then. The header writes the values as they are,
  never changed: a value with `(`, `)`, `%`, `;` or a character outside
  plain ASCII, a blank project, a sha256 that is not 64 hex digits, and a
  sha256 or a post without a project are refused by name.
- **Siemens 840D:** the opening block states G94. The tool call selects
  the first cutting edge, for example `T12 D1 M6`. Each G53 retract, the
  program end included, is `G0 G53 Z.. D0`.
- **Siemens 810M:** an arc in G18 or G19 writes its plane axes first.
- **Siemens Sinumerik Lathe (808D and 801T, drafted):** one turning post
  (`sinumerik-lathe.cps`) supports Sinumerik 808D and Sinumerik 801T in
  Siemens mode. Both variants write `;` comments without reserved
  characters, no `%` line, `N` sequence numbers, `CR=` arcs split at
  quadrants, `G75` tool change moves, `G96 S LIMS=` with `G97` before
  threads and tool changes, `G4 F` dwells alone in their block, and `M2`
  at program end. The 808D variant writes `G290`, `DIAMON`, `G710`/`G700`,
  `CYCLE81`–`CYCLE85`, `CYCLE840`, and `CYCLE99` (or `G33`). The 801T
  variant writes `G23`, `G71`, plain moves for drilling, and `G33`
  threading passes. Both variants refuse the 808D ISO dialect (`G291`),
  Sinumerik 802 controls, `LCYC` output on 801T, live tooling, and frame
  commands. Both rows stay **drafted** until a user with the machine runs
  an air cut and reports the result through the **Machine support report**
  form before the row says **supported**.

  | Variant | Control | Status |
  |---|---|---|
  | `808d` | Siemens Sinumerik 808D turning (Siemens mode) | drafted |
  | `801t` | Siemens Sinumerik 801T turning (Siemens mode) | drafted |
- **Mach3:** extended work offsets G59 P7 to P254 are written. The
  sequence numbers stay inside the Mach3 limit, and the header sets the
  G64 path mode.
- **Mach4:** a back-bore with a dwell of 0 posts G85. A whole-second dwell
  has a decimal point, for example `P1.`. The post writes a comment that
  states the smoothing request.
- **Mach4, the same tool:** the post option **Skip tool change for the same
  tool** (`skipSameToolChange`, off by default) writes no spindle stop, no
  retract and no `M6` between two operations of a setup that use the same
  tool, speed and direction. A new speed or direction stops and retracts, with
  no second `M6`. A new tool, a new setup or work offset, a stop between the
  operations, a hand-loaded tool and a probe get the full change.
- **LinuxCNC:** the header clears G92 offsets and states G97. In preview
  mode the probe measure check is guarded. The comment guard also finds
  active comment keywords written with spaces, and PYRELOAD.
- **LinuxCNC, manual tool change:** on a machine that states
  `tooling.tool_change: "manual"`, the post writes `M5`, a message that
  names the tool, and `M0` after each `T<n> M6`. The program continues
  with `G43` after the operator starts the cycle again.
- **LinuxCNC and Tormach:** a small blend tolerance does not write G64 P0.
- **Tormach milling:** the post writes G54.1 P1 to P500 work offsets, M4
  reverse spindle, and G41/G42 in control and wear compensation. It
  refuses G74 tapping by name.
- **Spindle hand:** a left-hand cutter posts M4. A post that cannot
  reverse the spindle refuses a left-hand cutter by name (see
  [Tools](@/guide/set-up/tools.md#create-and-edit-a-tool)).
- **Fanuc-family numbers:** Fanuc, Haas, Mazak, Doosan DNM and Fanuc
  Lathe write a decimal point on whole-number lengths, angles and
  feed-per-revolution words, for example `Z14.`. This prevents a control
  with DPI=0 from reading that number as least increments.
  Fanuc, Doosan DNM and Mazak also write the point on a whole feed word,
  for example `F80.`. Without the point, a control can read a whole inch
  feed in units of 0.01 inch/min. The capped rotary feed of Fanuc and
  Doosan DNM has the point too.
- **G84 tap feed:** Fanuc, Doosan DNM, Mazak, Siemens 840D, Tormach and
  LinuxCNC write the exact tap feed in the G84 block, for example `F34.5`
  and not `F35`. The word has three decimals in mm/min and four decimals
  in inch/min, without trailing zeros. A whole tap feed is `F750.` on
  Fanuc, Doosan DNM and Mazak, and `F750` on the other three. Each post
  compares the pitch that the control reads (the written F divided by the
  written S) with the programmed pitch. A difference of more than
  0.01 percent refuses the tap by name. No G84 is written then. Change
  the spindle speed or the pitch so that the two words hold the pitch.
- **Indexed work offsets:** grblHAL and TinyG accept G54 through G59
  for indexed work. An offset beyond that range is refused.
- **Comments on a Grbl-family control:** the Grbl, grblHAL, FluidNC,
  Carvera, Grbl laser and G-EDM posts write no `?`, `!` or `~` and no
  non-ASCII byte into a comment, because a Grbl control reads those
  characters as real-time commands (status, feed hold, cycle start). A
  non-ASCII character in a name or note is written as `_`. The TinyG post
  also leaves out `%` and writes `_` for a non-ASCII character in a user name
  or note.
- **Tool loaded by hand on grblHAL and FluidNC:** the program stops at `M0`
  and asks for a new Z zero. Set it at the stop if the control lets you jog
  there. Do not resume without it: the program would cut with the previous
  tool's Z zero, and a longer tool cuts deeper. If it will not jog:
  for the program's first tool, reset, set the Z zero and start at the top.
  For a later tool, reset, post that tool as its own program, set the Z zero
  and start that program. It stops at the load stop again: the zero is set
  now, so resume. Do not restart in the middle of a program: a reset can
  change the units and the work offset.
- **grblHAL indexed A:** the generic grblHAL four-axis machine has one A
  table about +X that indexes between operations. The post retracts to the
  machine's Z, writes a separate absolute `G0 A` block before the XY
  traverse, and cuts the indexed linear moves in G94. An angle that the
  declared A travel or positioning step cannot reach, an indexed move
  without a starting angle or without X Y Z, and a simultaneous (wrapped) A
  move are refused by name. The three-axis grblHAL machine refuses a tilted
  move by name.
- **Grbl 1.1 indexed A:** stock Grbl 1.1 has three axes. For a Grbl build
  with an A axis, `grbl-4axis.mch` states one A table about +X. The post
  writes A only for the machine model "Grbl 4-axis", so keep that name when
  you change the file. The post
  lifts to the machine's Z, writes `G0 A` alone on its line, traverses X Y,
  and cuts the tilted operation in G94. An upright operation writes `G0 A0`
  the same way. A rotary operation (Rotary Guided, Rotary Parallel) that turns
  A between its cuts gets the same lift and `G0 A` for each turn. A cut that
  turns A is written in inverse-time feed: `G93`, with an F on every `G1`,
  then `G94` again. Its F gives the tool tip the operation's feed on the part.
  A move that would run X, Y, Z or A over its `max_normal_speed` is refused,
  and the message names the feed that this move permits. A does not roll over:
  a cut that goes on past 180 degrees needs an A travel that the machine really
  has. An arc while A turns, a drill cycle in a rotary operation, a move of it
  with no A angle while A is not at 0, a B or C tilt, an angle past the stated
  A travel, a drill cycle or an arc on a turned side, a setup
  that turns the part, and a machine with no safe Z are refused by name. The
  program ends with A at the angle of its last operation; the next program
  states its own A first. Every other machine file refuses a tilted move, as
  before. This output is not verified on a machine: run an air cut first.
- **FluidNC A axis:** the FluidNC post writes the same A output, with the
  same refusals, for the machine model "FluidNC 4-axis" only
  (`fluidnc-4axis.mch`; keep that name when you change the file). The `a:`
  axis of your FluidNC configuration must state its steps per degree. State
  the `max_rate_mm_per_min` of each axis as its `max_normal_speed` in the
  machine file. The post checks the programmed A against the A travel of the
  machine file. It cannot see the A work offset, so the check assumes an
  offset of 0. With any other A offset, set `soft_limits: true` and the real
  `max_travel_mm` for the `a:` axis: FluidNC does not check the travel by
  default. Keep `idle_ms` at 255, so that the table also holds its angle at a
  stop. Home the machine before each program. A does not roll over, so an
  index across the +/-180 seam turns the long way, close to a full turn, at the
  safe Z: the part and the fixture must clear that whole swing there. This
  output is not verified on a machine: run an air cut first.
- **Tormach indexed A:** after an index, a section that does not state its
  first A angle is refused, unless the section declares fixed vertical
  milling.
- **Haas work offsets:** offsets 7 to 105 are written as `G154 P1` to
  `G154 P99`, on a line of their own. In a setup at a G154 offset, a probe
  that reports and stops (measure only) posts. A probe that sets a work
  offset is refused by name: it can write only G54 to G59, so it would move
  one of those (perhaps another fixture's zero) and leave the G154 offset
  uncorrected. Set the probe to report and stop, or use a setup in G54 to
  G59.
- **Haas feeds:** a stated feed that rounds to zero in the output unit, is
  not positive or is not finite is refused by name, and the post writes no
  `F0`. Later moves and checks of that program are not written.
- **Haas A about X:** with an A rotary about X, the post indexes between
  operations (3+1): `G53 G0 Z`, then `G0 A`, and it returns the table to A0
  at the end. An A that turns inside an operation (wrapped A, Rotary
  Parallel) is written in G93 inverse time. With the option **Use rotary
  brake codes** the post wraps the move in `M11` (unclamp) and `M10`
  (clamp). The Haas VF-2 + HRT210 machine states an A rate of 4500 deg/min.
- **Haas A B trunnion:** on a machine whose A tilt carries a B platter (a
  trunnion table), the option **Turned setups on an A B trunnion**
  (`trunnionSetups`) says what a setup's part turn means. **The trunnion
  turns them** (`index`) indexes A and B to each setup's part turn (3+2);
  **Clamped that way (A0 B0)** (`clamp`) keeps A0 B0, because you clamp
  the part turned. The default, **Refuse turned setups**, refuses a turned
  setup by name and tells you to set the option. Setups that share one
  work offset post their offset when the post indexes them. On a trunnion,
  **Use rotary brake codes** also writes `M13` and `M12` for B.
  A simultaneous section on such a trunnion (A and B turn inside one
  operation) posts on a classic control, which has no tool centre point
  control: the post solves the joint positions itself. It indexes to the
  first move as a 3+2 section does, writes `G93 G1 X Y Z A B F` blocks in
  inverse time, and ends with `G94`; with brake codes it unclamps before the
  first G93 block and clamps after. A rapid inside the section moves Z first
  when it rises and X Y first when it falls. A rapid that turns A or B is
  timed by the machine's stated axis rates, and refused by name when the
  machine states none. A tilted move that the post cannot solve is refused,
  never left out of the program.
- **Haas probing on a classic control:** seven options, whose defaults keep
  the earlier behaviour, let the probing macros run on a classic control
  with a spindle probe that its own macros switch on and off. **Probe skip Z
  (#5063)** `length` (default `work`) keeps a touch's Z as `#5063` less the
  active tool's length and wear; **Probe trip checks** `mcode` (default
  `position`) writes `G31 ... M78` on a protected move and `G31 ... M79` on
  a touch instead of reading `#5061` to `#5063`; **Probe on block** and
  **Probe off block** (empty by default) are the blocks written before a
  section's first probe move and after its last (a probe on block without a
  probe off block is refused by name); **First probe touch variable**
  (default `#100`) and **First probe result variable** (default `#190`) set
  the first macro variable of the trips and of the results (a touch whose
  variables would pass `#999` or run into the result variables is
  refused); **Tool loaded by hand** (default `0`) names a tool that you
  loaded by hand: the program checks `#3026`, writes no `T.. M6`, and a
  stream that calls another tool is refused. These are options of their
  own, not part of the **Classic** control generation.
- **LinuxCNC and Tormach probing:** the `G10 L20` offset writes and the
  deviation `DEBUG` lines are guarded by `#<_task>`, so a preview run does
  not write an offset.
- **Rotary words:** the posted A and B words take the branch that is nearest
  the letters that the machine holds and that lies inside the stated rotary
  strokes. The travel check refuses a resolved branch that the machine cannot hold.
  A program near a pole, or one with a limited stroke, can therefore post
  different rotary words than before.
- **AC trunnion datum:** a setup can state where its AC trunnion A pivot
  stands and the point its work offset is set on (Setup > Machine; MCP
  `set_setup_trunnion`). The Mach4 post writes the program from that datum,
  and a post that cannot read it is refused by name. One file refuses setups
  that share one work offset with different resolved datum shifts. The
  non-RTCP AC trunnion pass also refuses, by name, a simultaneous 5-axis
  section whose work offset origin is not at the world origin, because it
  would post motion about the wrong point.
- **Part-in-spindle:** two setups that post one work offset word with
  different work zeros, or one `G43 H` register with different stick-outs,
  are refused by name, because the control holds one value for each word or
  register.
- **Fixture strike refusals** name each fixture that reproduces the strike,
  and the machine table when it is one of them.

Post options can belong to the document or to one setup. A setup can
follow the document or keep its own options. Agents can inspect and edit
these choices with `get_post_options` and `set_post_options`; see
[AI agents (MCP)](@/guide/automate/mcp.md).

### Fanuc AI contour control

With **Fanuc** selected, open the Post options' **Smoothing** group.
**AI contour control (G05.1)** is off by default. Enable it only if the
control has that option. **AI contour control level** supplies the R
value, from 1 to 10 (default 5); it is the controller's machining
condition level, not a tolerance in mm.

For example, enabling it at level 5 writes `G05.1 Q1 R5` after the
operation preamble. `G05.1 Q0` cancels it at the operation's end and
before a canned cycle. Probe sections do not enable it, and `G05.1 Q0`
stands before each G31 probe skip. In a section with tool centre point
control, the post also writes `G05.1 Q0` before the `G43.4` block and
enables it again after it, so the leaned cut still runs under AI contour
control. A level outside
1–10 is refused by name; the standalone post also reports "G05.1 Q1
takes R1 to R10; not written" and emits no enable word.

This option owns the AI contour words when enabled. It does not also
write the operation's tolerance-based Smoothing request. With the option
off, that request alone gives "SMOOTHING NOT WRITTEN - G5.1 STATES NO
TOLERANCE". Check the control's level settings and prove out the program.

### Fanuc Manual Guide i blank

In the Fanuc Post options' **Header & comments** group, **Manual Guide i
blank (G1902 / G1900)** is off by default. Enable it only on a control
with Manual Guide i. It writes the setup's supported stock blank once,
after the unit selection and before the first operation.

A machine-aligned box uses `G1902`: B, D and H are its X, Y and Z sizes;
I, J and K locate the work origin from its minimum corner. For example,
a 100 × 60 × 20 mm box with the work origin at the centre of its top
writes `G1902 B100. D60. H20. I50. J30. K20.`. A Z-axis cylinder whose
axis passes through the work origin uses `G1900`: D is diameter, L is
length, and K is the positive-Z end face's distance from the work origin.

Unsupported stock produces a `NO BLANK BLOCK` comment with its reason,
and posting continues without a blank block. Examples include stock from
a model or previous setup, rotated stock or WCS, X/Y-axis cylinders,
a Z cylinder whose axis is off the work origin, and a first operation that
turns a rotary axis (the blank block states no work plane, so the comment
reads `FIRST OPERATION TURNS A ROTARY AXIS`). Correct the stock or
define the blank at the control; CamCraft does not substitute a box.

### Explain G-code

Tick **Explain G-code (add a comment to each block)** on the document or
setup post page to append plain-English
comments to supported blocks. These posts support this option: Fanuc, Fanuc
Lathe, Haas, Mazak, Doosan DNM, Tormach PathPilot (milling, lathe and
plasma), LinuxCNC, grblHAL, TinyG, Makera Carvera, Mach4, Siemens 840D,
Siemens 810M, Generic ISO Wire EDM and Sinker EDM (ISO). The comments do
not change executable words or motion. Fanuc-family posts omit an
explanation when it would exceed the block length budget. Explain is off
by default; a post without explanation support refuses the option. The
program gets longer. The change is one undo step.

### Stops between setups

For a setup-change stop, Haas, Mazak, Doosan DNM, Sinumerik, Heidenhain,
grblHAL and TinyG lift Z and name the next setup before the M0 or M1.
Ordinary operation stops keep their existing behavior. Heidenhain uses the
section's work clearance and refuses missing or unsafe clearance; it
preserves a tip already above that height. Carvera refuses setup-change
stops because stock Makera firmware implements neither M0 nor M1 as a stop:
choose **One file per setup** or **Run straight on** under **Between
setups**. Sinumerik refuses a missing machine retract. This does not
establish a safe home position for every machine: inspect the retract and
the setup before running it.

### Heidenhain DIN/ISO and Klartext

The **Heidenhain** (DIN/ISO) and **Heidenhain Klartext** posts read one
dialect table for the stated control and NC software. A control or a
version that the table does not know is refused by name. A control
without DIN/ISO programs is refused by the DIN/ISO post. G247 is refused
where cycle 247 does not select a preset-table row.

The DIN/ISO post:

- G62 writes the finish or rough filter mode (P01) where the control
  takes it. A tolerance T outside the documented range of the control is
  refused.
- PECK and DEEP holes post the checked chain as plain moves. The post
  writes no `G205` and no peck `G200`.
- G200 and G205 follow the control. The iTNC 530 340 49x and older
  controls get no Q395 on G200, and no Q208 or Q395 on G205.
- The post writes F in whole mm/min, so a feed under 0.5 mm/min would
  post as F0. Such a feed is refused by name ("... writes F0 - this post
  writes F in whole mm/min, so use 0.5 mm/min or more - refused, not
  posted"), once for each program.
- A G207 rigid tap with a set-up clearance Q200 of 0 posts, with a warning
  line in the program: `WARNING G207 Q200=+0 - NO SET-UP CLEARANCE TO
  ACCELERATE BEFORE THE THREAD`. The R plane is your choice, so the
  program says so and posts; check that the tap has room to reach speed.
- Notes are cleaned of `(`, `)`, `%`, `;`, `*` and `~` before they are
  written.
- Each dwell is G04 F.
- A helix (a helical ramp entry, thread milling) is written as polar
  `G12` or `G13` blocks in the form `G91 H.. Z..`. A helix whose computed end
  point leaves the end of the path by more than the machine's arc tolerance,
  capped at 0.016 mm, is refused by name.
- On a machine with a manual tool change at the upper position, the post
  retracts with M92, writes M6 and stops with M0 at each tool change.

The Klartext post writes drilling (cycle 200), rigid tapping (cycle
207), floating tapping (cycle 206) and the dwell (cycle 9) for each iTNC
530 release from NC 340422. On NC 60642x-04, cycle 200 also gets
`Q395=+0` (depth to the tool tip). The post refuses NC 340420 (cycle 247
sets a datum there) and a release that the dialect table does not know.
It also writes these cycles for a TNC 640 on a machine with the manual
quill change. Cycle 200 gets `Q395=+0` from NC 34059x-04. Cycle 247 is
`247 PRESETTING` from 34059x-08 (`247 DATUM SETTING` before). Cycles 206
and 207 are `206 TAPPING` and `207 RIGID TAPPING` from 34059x-11
(`.. NEW` before). On 34059x-09 and -10 the post refuses a tapping
cycle, because the manuals of these releases show two name forms. The
post refuses the TNC 320, the TNC 620 and the TNC7, and a TNC 640 with
an automatic tool changer.
A helix, for example a helical ramp entry, posts as `CC` followed by
`CP IPA IZ DR`. A helix whose computed end point leaves the path end by more
than the arc tolerance is refused by name.
Peck and deep holes post as explicit moves. An arc
whose radii differ inside the arc tolerance of machine parameter MP 7431
is accepted. Like every post, they refuse a tool number above the
`tooling.max_tool_number` of the machine (254 on the Fehlmann Picomax 55).

### Heidenhain Klartext on the Fehlmann Picomax 55

Select **Fehlmann Picomax 55 (iTNC 530)** as the setup's machine and
**Heidenhain Klartext** as its post. The post writes a conversational
`.H` program for NC software `340490-03`. The **Heidenhain** entry
writes DIN/ISO `.I` programs.

Use one metric setup, a defined stock blank, and one preset row that the machine's control
holds (1–5 on the Picomax 55 machine file).
Place the clearance plane above the stock. Each operation must start and
finish at or above that plane. The post supports three-axis straight moves, plunges, and constant-height
XY arcs. It applies the work origin to the blank, points, and arc centers.
It writes cycles 200, 206, 207 and 9 (see the section above). It refuses
probing, tilted tool axes, helices, and control-side cutter compensation. Select Off or the machine's M8
flood circuit for coolant.

Use a flat, ball-nose, bull-nose, or chamfer mill. Each tool number
must identify the same cutter and geometry throughout the program.

The machine definition states a spindle range of 50–9000 rpm. The post
checks the requested speed against the stated range. The bundled machine
definition gives rapid rates only. The post checks the numeric range of
each feed word. Verify axis-specific cutting feeds and machine-coordinate
travel for the physical setup.

Start with the spindle stopped and the quill at its upper tool-change
position. At the initial stop, verify the quill is coupled for three-axis
operation, W is fixed at the position used to set the preset, and the
active tool axis is +Z. Check that the preset row has X, Y, and Z values,
its basic rotation is zero, and no coordinate transformations are active.
Check the tool table and confirm clear space for the full retract and transfer. The program
uses `M140 MB MAX`, which moves along the active tool axis toward the
active travel limit. At each installation stop, confirm the quill is at
the physical tool-change position and the spindle drive is off before
handling the tool. After the retract with the called tool, confirm its
actual height clears the entire XY transfer before resuming. HEIDENHAIN documents that
preset cycle 247 has no effect in Test Run. Check the selected physical
preset independently. This profile has software tests. Acceptance on the
target control and machine is pending. [iTNC 530 manual, §§7.4 and 8.9](https://content.heidenhain.de/doku/tnc_guide/pdf_files/iTNC530/34049x-neu/en/bhb.pdf)

## What is checked before anything is written

The post is a gate. It writes the program only when all of these hold:

- every operation has a tool that exists and can cut that kind of
  operation;
- every operation has been generated, and nothing it depends on has
  changed since (no **stale** operations);
- no operation carries a warning that blocks posting;
- the program as a whole verifies: the simulated stock shows no gouge into
  the part, no move strikes a fixture, and no move exceeds a limit the
  mounted machine states, such as axis travel or spindle speed.

An Adaptive fallback to **Offset rings** raises a visible advisory
warning with the number of affected areas. For example, one area the
planner could not cut adaptively appears as "Adaptive fell back to
Offset rings on 1 area". Read the toolpath notes for each area and its
reason. This warning does not hold the post because the rings are
verified; collision and gouge warnings still block it.

For part-source Engrave and Trace, simulation accepts the intended mark
only on the selected part or parts. Neighbouring parts remain subject to
the gouge check. Selecting one part does not permit a mark on another.

If any check fails, **nothing is written**; a program already at that path
is left unchanged. See [Reading a refusal](@/guide/reference/refusals.md).

The write itself is safe too. Post writes each program to a temporary file
beside its destination and then puts it in place. A set of files (one per
operation or one per mount) replaces the earlier output only when every
file is written. If a write fails, the message names the file ("cannot
write ..."), and the earlier programs at the destinations stay as they
were, byte for byte. A destination that is a symbolic link gets the program
at the file the link points to. Post refuses by name a destination that is
read-only, that is not a regular file, or (on macOS and Linux) that has
more than one hard link, because replacing it would cut it off from its
other names.

## More than one machine

When setups use different machines or posts, Post writes one NC file per
machine and post, and checks each one against its own machine.

## Before you run it

Passing the gate means CamCraft found nothing wrong with the program
against the model, stock, fixtures and machine facts it knows. It does not
know everything about your machine and setup. Read the program, run it in
your control's own simulation if it has one, and dry-run it with the
spindle off and Z raised before cutting material.

## Headless posting

The command-line tool `camcraft-cli` can drive CamCraft without the window,
including as an MCP server for AI agents (see [AI agents (MCP)](@/guide/automate/mcp.md)). The standalone `post` tool runs a
`.cps` script over a cutter-location file; it does not run the document
checks above, so its output is not verified.

Which unit the program is written in, and where its coordinates are
measured from, is on [Units and coordinates](@/guide/reference/units-and-coordinates.md).
