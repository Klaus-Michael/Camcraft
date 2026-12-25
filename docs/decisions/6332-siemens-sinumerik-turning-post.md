## #6332 - Siemens Sinumerik 801T and 808D turning post

**What was decided.**
Add one clean-room Siemens turning post, `assets/posts/sinumerik-lathe.cps`,
registered as `"Siemens Sinumerik Lathe"` in `BUILTINS` and `LATHE_POSTS`.
The post supports two Siemens-mode variants through its `variant` option:
`808d` (default) and `801t`. It refuses 808D ISO dialect (`G291`) and
Sinumerik 802 machines by name.

- Frame and formatting: no `%` line, `;` comments stripped of reserved
  characters (`%`, `&`, `'`, `?`, `!`, tab, and `$` on 801T), `N` block
  numbers in steps of 10, 127-character block limit including LF, `=` on
  multi-letter addresses, fixed decimal places on lengths/feeds/leads,
  integer formatting on `N`, `T`, `D`, `M`, `P`, and `M2` at program end.
- Safe start: `G290` alone in its block on 808D, then `G18 G90`, `DIAMON`
  (808D) or `G23` (801T), feed mode (`G95`/`G94`), `G40`, `G60`/`G64`,
  unit code (`G710`/`G700` on 808D, `G71`/`G70` on 801T), and work offset
  (`G54`–`G57` on 801T; `G54`–`G59` and `G507`–`G532` with MD28080 on 808D).
- Arcs: `CR=` radius format in `G18`, split at quadrant boundaries so each
  arc sweep stays at or below 90 degrees, with start/end radius agreement
  checked to the output resolution.
- Tool change and spindle: `G75` fixed-point move before `T<n> D<d>` (with
  `M6` only when configured), `G96 S LIMS=` in one block, `G97` before
  threads and tool changes, and spindle/coolant M codes in their own blocks.
- Cycles and threading: `CYCLE81`, `CYCLE82`, `CYCLE83`, `CYCLE84`,
  `CYCLE840`, `CYCLE85`, and `CYCLE99` (or `G33`) on 808D; plain moves and
  `G33` passes on 801T (no `LCYC` or `R` parameter output).
  - Centre-line drilling, reaming, and tapping select `G17` before the
    first Z move so tool length acts along Z across approach, cycle/plain
    moves, and retract, then restore `G18` after the last retract (`801T`
    p. 137; `808T` p. 123). Under `G17`, `CYCLE83`/`CYCLE84`/`CYCLE840`
    pass `AXN=3` (Z).
  - `CYCLE99` validates every field of `ThreadCycle` before writing a
    block: refuses `StartInAir !== true`, `Alternating`, `RepeatEachDepth`,
    `ChipBreakDips`, non-zero `Taper`, mismatched `Hand`, one-pass threads,
    `MinimumDepth`-clamped constant-area ladders, and `APP + ROP >= span`,
    naming `threadingMode=g33` as the way out. It maps `InfeedAngle / 2`
    to `IANG`, selects `VARI` `300101`–`300104` (external/internal,
    constant depth vs constant area), and shifts `SPL` inward by `APP`
    (`Lead`) so the physical run-in start never leaves the checked start
    point.
  - Inch `CYCLE84` and inch `CYCLE840` (with encoder, `ENC=0`) are refused
    by name under `G700`: the 808D sheet (`808T` p. 175, p. 177) states
    `PIT` in mm without confirming `G700` scaling, so the post refuses
    rather than risking a broken tap (way out: `useCycles=false` plain
    moves under `G700 G95` or metric units).
- Feed-mode safety: threading and tapping always ensure `G95` is active and
  refuse `G96`; non-threading moves restore the configured feed mode and
  rewrite `F`.
- Units: the program unit is the document's (`postOptions.Units`). The 801T
  basic system, whose unit `F` keeps under `G70`/`G71`, is the post option
  `basicSystem801t` (`mm` default, or `inch`), never `machine.units`: no
  shipped post takes a unit from the machine file
  (`no_shipped_post_takes_the_program_unit_from_the_machine_file`).

**Why.**
Sinumerik 801T and 808D share the Siemens-mode frame (`;` comments, `=` on
multi-letter addresses, `G18`/`G90`/`G95`, `LIMS=`, `G33`, `G75`), while
differing in program name limits, diameter/unit words, work offset counts,
and cycle syntax. One post with a `variant` property avoids duplicating the
lathe meridian and safety logic. The 808D ISO dialect (`G291`) depends on
machine data (`MD10881`, `MD10884`, `MD10886`, `MD10890`) and resembles
Fanuc lathe syntax, so it is refused here and deferred to a separate
Fanuc-based variant. Both 808D and 801T rows remain `"drafted"` in the
guide until a user with the machine runs an air cut and submits a Machine
support report.

**What was considered and dropped.**
- Basing the post on `sinumerik-810m.cps`: dropped because 810M turning
  facts do not match 801T/808D.
- Emitting `I`/`K` arc centres: dropped until the diameter-vs-radius unit
  of `I` under `DIAMON`/`G23` is verified on hardware; quadrant-split `CR=`
  arcs avoid the ambiguity.
- Adding a `"G76 cycle"` UI threading row in `post_options.rs`: dropped
  because Siemens uses `CYCLE99`, not `G76`; `threadingMode` in
  `declaredOptions` exposes `CYCLE99` vs `G33` directly.

**Cost to change later.**
Low. Enabling `I`/`K` arcs, `LCYC` cycles on 801T, or `CYCLE95` on 808D
adds an opt-in property in `assets/posts/sinumerik-lathe.cps` with its own
golden and refusal tests.
