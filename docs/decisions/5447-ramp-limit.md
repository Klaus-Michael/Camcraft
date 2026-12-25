## #5447 - A tool's maximum ramp angle, judged by verify

**Decided.** A tool may state its maximum ramp angle
(`ToolCatalog::max_ramp_deg`, ISO 13399's RMPX: above 0, at most 90
degrees). Verify gets a law, (d5) `ramp_limit`, beside the plunge depth law
(d3) and the thin-stock law (d4, #5681). It names each feed move that goes down steeper than that angle while
stock stands under the cutter's flat: `Warning::RampTooSteep { at, deg,
limit_deg, mm }`, once per move, at its deepest bite. Steep feeds that
follow each other are one descent, read from the descent's start. The finding is
advisory, as `PlungeTooDeep` is (#3525): nothing gouges and nothing
collides, the risk is the tool, so it does not hold the post. A tool that
states no angle keeps the law silent, so every program and verdict is
unchanged until a tool states one.

**What the law reads.**
- The angle: a straight move's own slope (90 for a plunge); a helix's
  exact pitch angle from its radius and sweep (its chords run shorter than
  the arc and read steeper); a vertical arc's slope chord by chord. A
  vertical (G18, G19) arc is read chord by chord whatever its ends do: it
  can dip through stock and end level or higher (review of PR #5626). A
  descent within 0.05 degrees of the limit is the limit.
- The stock: under the flat only (the radius less the corner radius, less
  the gouge tolerance), at the tool's own profile height there. Stock under
  the corner or beside the side is side cutting, not ramping. Each station
  along a steep segment reads the rest model's surface before the move,
  capped at the start of the descent, as (d3) caps it.
- The descent (review of PR #5626): steep feeds that follow each other are
  one descent, read from its start. Before, each feed was read from its own
  start, so a feed that drops less than the gouge tolerance (0.01 mm) could
  never convict, and a ramp or a ring in short chords passed however deep it
  ended. A drop within the tolerance also carries the descent over the level
  or shallow steps that follow, as long as the drop and the steps together
  are steeper than the limit: a ramp on rounded coordinates is such a
  staircase. The law reads those steps too, at that slope. A rapid, a lift,
  a leaning move or a shallow pass closes the descent. The program ahead's
  re-read uses the same descents. Cost: each short feed of a steep ramp is
  one finding, as each long feed is.
- The program ahead: the operations before this one in the setup cut too,
  so a conviction is re-read against their stock, as the rapid and plunge
  convictions are. It stands while the prior stands above the cutter by
  more than the gouge tolerance, and then names the smaller of its two
  depths. A prior that cannot be read leaves it as found, and so does a
  prior whose lattice (read one cell out) does not hold each in-stock
  point of the flat: the stock it does not hold is unknown, and unknown
  stock is the raw stock (review of PR #5626).
- The prior grid (takeover refresh of PR #5626 over #6260): the re-read
  reads the sure prior grid (`prior_reread::acquit_ramps`, next to
  `acquit_dives`), not the centre-sampled grid, so main's rule that a
  cell-centre sample is no proof of air holds for this law too. No sure
  grid: the findings stand. Cost: an entry whose flat runs on the edge of
  the earlier cut stays named (the cells there are only partly cut). A
  copy of the first part's pocket keeps 36 of its 66 findings; the pin
  now says that each finding of the copy is also one of the first's and
  no deeper, and fewer. Dropped: the centre grid for this one law. The
  finding is advisory, but that goes against #6260 and gives a reviewer
  two grid rules to check.
- The kinds: the area and boundary modes (pockets, slots, adaptive,
  contours, faces, bores and their entries). The kinds that go down by
  design (engrave, carve, cone, 3D finish and the multi-axis and turned
  families) and a move whose tool axis leans off the upright stand it down.
  A tilted 3+2 frame passes no angle.
- The stamp: the verdict is cached with the path, so the angle rides the
  operation's stamp (`stamp_tool`). Stating, changing or clearing it marks
  the tool's operations Stale until they are generated again. A tool that
  states no angle writes no bytes, so no saved cache moves.
- The file: a saved cache that holds a `ramp_too_steep` finding steps the
  project file to the conditional version 112 (`RAMP_LIMIT_PROJECT_VERSION`,
  the step above #7127's v102 and every earlier conditional step on main;
  the PR first took v96, then v98, then v102, and main's #5985 (v96),
  #5455 (v97), #4718 (v98), #6132 (v99), #6509 (v100), #5172 (v101) and
  #7127 (v102) took or passed those numbers, so the step moved to the next
  free number; on the 2026-12-23 merge of main, #6137 (v103), #7882 (v104),
  #7907 (v105), #8037 (v106) and #4095 (v108) had taken the numbers above
  it and open #8322 took v109, so the step moved to v110; on the 2026-12-24
  merge of main, #6374 (v109) and #6645 (v110) had taken those numbers and
  open #7478 takes v111, so the step moved to v112), and this build
  reads it natively. An older
  reader has no such warning tag; without the step it refused the whole
  file as unreadable JSON, with the step it refuses it by its version. The
  tool's `max_ramp_deg` key alone does not step the file: catalog keys are
  additive (#898), and an older reader skips them. Dropped: leaving the
  finding out of the saved cache (the finding would be lost on a reopen
  with no sign, against "Log diagnostics. Never hide them"). This is a
  breaking change to the file format (review of PR #5626).

**The carried descent, taken before the push.** Chosen: the run form of
this law gave way to the carried-descent form above, with the pins of
`ramp_descents.rs`, before the refresh pushed. Why: the review of PR #5626
under the safety floor rules that a contiguous run of steep descending
feeds is judged as one descent; the run form closed that rule as written,
but a staircase of rounded coordinates - drops inside the gouge tolerance
joined by level treads - still read clean, the same missed-descent class.
A peer's released result offered the carried form with its own green gate,
and its release record on this issue names the PR comment that carries it.
Both facts were verified against this branch by code reading: the
staircase hole was real in the run form; the prior re-read already used
one cap. Dropped: pushing the run-form head and hardening in a follow-up -
it would ship a known safety-class hole one review cycle sooner, against
Safe and clean over Steady flow. The two run-form pin tests went with the
form; `ramp_descents.rs` pins the class rule, the staircase and the prior
re-read.

**Considered and dropped.** Holding the post: a steep entry wears or
breaks a tool, it does not cut the part wrong, and a held post would make a
catalog angle a new way to stop a working program. Judging the whole
cutter disc: a bull nose's corner and an end mill's side cut beside any
descent, and the maker's angle is about the face under the tool. Judging
rapids: law (d) already owns a rapid into stock. Reading the angle from the
operation's own entry settings: the path is what the machine runs, and a
helix or ramp angle set in the operation is not the only way down (rest
entries, re-entries, plunges).

**Cost to change.** The law reads one optional number on the tool. Making
it hold the post is one line in `blocks_post`. Holder or insert data that
gives a different limit per diameter would replace the one number with a
lookup; the law's reading stays.
