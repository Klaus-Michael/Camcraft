## #3370 - Verify: the gouge and collision laws read the tool meridian

The solid law judged a form mill (#3369) as the flat cylinder of its
diameter and flute length, and a flat- or ball-tip taper (#3368) as the
sharp cone of its angle. The first over-reports; the second sits inside
the real tip and can miss a gouge near it. No operation reaches either
tool yet (the operation doors refuse both), so no posted program was
judged wrongly. This change makes the verifier ready for #3375.

**What was decided**

- **An outline on the cutter.** `Cutter` gets `outline: Option<Outline>`.
  `Cutter::of` sets it for a form mill and for a flat- or ball-tip taper
  whose `Tool::meridian()` is sound. Every other tool keeps `None` and its
  kind's atoms, so the old kinds keep identical verdicts.
- **Copy, by a fixed array.** `Outline` holds the meridian points and the
  cutting flags in arrays of `spun::MAX_POINTS` (64), the most points a
  drawn outline may carry. `Cutter` stays `Copy`, so none of its many
  callers changes.
- **Outer split, sag 0.001 mm.** `Cutter::atoms` builds the outline's atoms
  with the tools crate's convex split (#3367) at `Bound::Outer`: a line is
  a frustum, a convex arc a torus zone, a concave arc chord frusta that hold
  the arc. The judged cutter stands at most 0.001 mm outside the real one,
  ten times under the usual gouge allowance. It can only over-report.
- **One new atom kind.** `Prof::Frus { r0, k }` is the meridian's frustum
  (rho = r0 + k s). The torus zone is the existing `Prof::Zone` (#4004).
  `Cone` and `Dove` stay for the old kinds; folding them into `Frus` would
  change old code paths for no gain in this issue.
- **The pilot is steel that does not cut.** `Cutter::pilot_top` is the top
  of the leading non-cutting segments. The solid law puts atoms under it
  with the shank and holder bands, so a pilot on the part reports
  `ShankHit { part: true }`, which holds the post, and never `Gouge`. Every
  other law reads the pilot as tool steel, as before.
- **The wall law.** The section law reads the walls above `tip_height`,
  where the cutter stands at its full radius; the band below is the solid
  law's. For an outline, `tip_height` and `lift_at` find the lowest height
  where the atoms reach the radius. A form mill's outline does not narrow
  upward (#3369 refuses an undercut), so its widest radius, the tool's
  radius, is its largest cutting radius, and the wall law reads it.
- **`Cutter::judged`** keeps an outline only while its widest radius and
  its top agree with the `ToolGeom` within 1e-6 mm. Otherwise the square
  stack stands in, as for a corner or a point that disagrees.

**Review fixes (Copilot review of 30f48891e)**

- **No cone fallback for a shaped taper.** `Cutter::of` sets `tip_angle`
  only for a sharp tip. A flat- or ball-tip taper whose outline is refused
  or that `judged` drops reads as the flat cylinder, which holds the real
  tip, never as the sharp cone inside it.
- **The top shoulder of a short flute.** The split adds no atom for a flat
  step, and a step at the very top of the outline has no atom above it.
  A band of the full radius, one sag (0.001 mm) thick, now stands under
  the flute top. It can only over-report.
- **Seats on real steps.** An outline atom over a real outward step, with
  both sides cutting, has `seat` set: its face may rest on the part with
  the tip's allowance, as a counterbore's face does (#4990). The seam of a
  split arc and the step over the pilot band get no seat.
- **The pilot in the rotary law.** `Cutter::pilot_band` is the top of the
  steel at the tip that does not cut: a form mill's pilot band, or a
  counterbore's pilot. The rotary law reads atoms under it as body, never
  as the flute: it checks them on a feed and does not carve with them. The
  counterbore part predates this change (#4990); it is fixed here because
  it is the same rule. The solid law keeps its #4990 reading of the
  counterbore pilot (a `Gouge`); both readings hold the post.
- **The keep-out of a swept frustum.** The avoid law stretches each atom
  over the move's Z span. A frustum's radius follows its own span, so it
  is read as its widest cylinder before the stretch. A steep chord no
  longer gives a keep-out far wider than the tool.

**Review fixes (second review round, head 63a8dc08d)**

- **A buried tip under a seat.** When a sweep crosses no facet past its
  allowance, the solid index tests whether the assembly is inside the
  part. It required the whole stack inside the part's box, so a long
  tool never passed that test. With a seat, a stepped cutter could rest
  its step on the top while its tip was buried in the part, with no
  finding. When no crossing passes the allowance, the test now reads the
  tip atom alone: an atom inside means the tip is inside. When a grant
  (a corner relief corridor, a thread wall) excused a crossing, the
  whole-stack test stays: a T-bone relief puts the tip past the model's
  wall on purpose. This holds for every cutter, not only outline
  cutters. It can only add findings.
- **The step over a pilot.** That step is no seat (`prev_cuts`); a test
  now pins it.
- **The rest of an outline cutter.** A flat- or ball-tip taper now has
  `tip_angle` 0, so the Envelope law read it as a flat end mill of its
  full radius and could claim rest that the narrow tip never cut. A
  cutter with an outline now gets `EnvelopeUnjudged` and holds the post.
  A taper whose outline is lost still reads as the flat cylinder there;
  the tool gate refuses every such taper for every operation today.
- **Rotary carving.** An outline frustum in the flute now carves with
  its narrowest circle (exact for a cylinder), as a bull nose carves
  with its flat. Before, it carved nothing, which could only over-report.

**Review fixes (audit of head fe045ed4e)**

- **The pilot is its own query.** The solid law asked about the pilot
  band, the shank and the holder together. A corner relief that excused
  a crossing of the shank then kept the whole-stack containment test,
  and a pilot buried in the part gave no finding. The pilot band now has
  its own query. It gets no relief grant: a relief is a place that the
  flute cuts, and a pilot does not cut. A split that kept the relief
  grant would lose a finding that the joint query had, when the relief
  excuses the flute; the test pins the two cases.

**Review fixes (review of head e0bbbdd86) and the merge of main**

- **`Cutter` literals from main.** Three test literals that came with
  `main` get `outline: None`. The merge had no text conflict, but it did
  not compile.
- **The widened spindle probe stays flat.** `nc_spindle.rs` (#7966, new
  from `main`) copies the cutter and widens it to a flat probe, so that
  a clear answer is sure. The copy kept the outline, and the probe reads
  its height from the outline inside the nominal radius. A taper that
  plunged beside a 0.5 mm pin and cut 0.05 mm of it read as clear. (A
  longer wall was caught by the ring outside the nominal radius.) The
  copy now drops the outline. The probe can name a feed
  that is only near the stock, as it does for a drill point.
- **The shank keeps its relief grant.** A test now pins this for a
  cutter with a pilot.

- **An outline cutter is held in rotary mode too.** `main` now sweeps a
  flat or bull-nose cutter in rotary mode (#7523). An outline cutter has
  a zero tip angle, so it would take that path. One check before it holds
  the post by name in the two modes, as it did before the merge.

**Left for later (second review round)**

- **A pilot in uncut stock.** The stock simulation removes stock with a
  pilot as if it cut. This predates the change for the counterbore pilot
  (`nc_cut.rs`, #4990). No operation takes a form mill yet. #3375 is the
  first issue that lets one; it must check a pilot against the stock.
- **The axial Boundary radius of an outline.** `section::Radius` reads
  only a cone as the first atom, so an outline cutter reads its full
  radius. This can refuse a move that fits, never pass one that does not.

**Considered and dropped**

- Make `Cutter` hold `Arc<[Atom]>` and drop `Copy`. It allows any number of
  atoms, but it changes every caller that copies a cutter, across four
  crates and many files over 400 lines.
- A new `Warning::PilotHit` variant. A clearer message, but each match on
  `Warning` in the app and the UI must change (14 files). The existing
  shank text names "shank/holder"; a later change can name the pilot.
- Use the per-depth radius of `section/radius.rs` for an outline. That
  reading is for a cone on a rim boundary path; for the outline, the
  nominal radius is already the largest cutting radius, and a wrong pick
  there would under-report.

**Cost to change later**

A new warning variant for the pilot is a small, separate change. `Outline`
grows `Cutter` by about 1.6 kB; if that cost shows in a profile, the
`Arc` form can replace it behind the same methods.
