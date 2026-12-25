## #6645 - Setup "Probe work offset" toggle (`SetSetupProbeWorkOffset`)

**What was decided.**

- Default probe operation parameters for `SetSetupProbeWorkOffset`: creates
  a `Probe` operation (`ProbeWCS<n>`, `order: Some(0)`, `SrcRef::Stock`)
  using the first `ToolKind::Probe` tool in the document library, with
  `ProbeMode::Face`, `ProbeDir::ZNeg`, `target` on the real stock surface
  at the stock centre (`stock_surface_target` in
  `crates/app/src/commands/setup_probe.rs`): X and Y are the centre of the
  setup's stock bounding box, and Z is the highest stock facet that a
  vertical ray straight down at that point hits (a hit at or below the box's
  `min.z` does not count). The `SetSetupProbeWorkOffset` command takes the
  target from this function. Job generation (`operation/job.rs`, for a
  setup-managed probe op) has two paths. With no incoming carried stock it
  takes the target from this function and raises the clearance to at least
  the stock box top plus 25.0. With incoming carried stock it does not call
  this function: X and Y are the centre of the carried stock box, Z is the
  top of the carried stock (dexel grid) at that point (above the carried
  box's `min.z`), and the clearance is raised to at least that Z plus 25.0.
  The creation default is
  `clearance_z: Height::of(HeightReference::TopOfStock, 25.0)`,
  `size: [0.0, 0.0]`, `approach: 5.0`, `tolerance: 0.5`,
  `overtravel: default_overtravel(0.5)`, and `set_wcs` matching the setup's
  work offset (`0..=5`).
- Command-creation validation: `SetSetupProbeWorkOffset::new` refuses when
  no setup exists (`"no setup in document"`), when no probe tool is in the
  library, when the setup has no stock yet, or when the setup's work offset
  is above G59 (`slot > 5` -> `"the work offset to set must be one of
  G54..G59"`, matching `probe_op::probe_params`).
- Target refusals: the target lookup refuses with `"no stock: set up stock
  first"` when the setup has no stock box, no stock entity or no stock
  facets, and with `"stock has no solid top surface at probe center (X, Y)"`
  when the downward ray at the box centre hits no stock facet above the
  box's `min.z` (for example a stock with a through hole at its centre).
  The command refuses with that message. Job generation without incoming
  carried stock fails the operation with it, prefixed by the operation name.
  With incoming carried stock, generation fails the operation (also
  prefixed by the operation name) when the carried stock was declared
  beyond what carried stock gives (`distrust_prior`: "cannot use declared
  stock beyond carried stock"), when there is no verified incoming carried
  stock ("has no verified incoming carried stock"), and when the carried
  stock has no solid top surface at its box centre ("incoming carried stock
  has no solid top surface at probe center (X, Y)").
- Syncing with `SetSetupWorkOffset`, safety floor, and format compatibility (breaking):
  `OperationMeta` and `OperationDto` gain `setup_work_offset_probe: bool`
  (default `false`, omitted from JSON when `false`). Any project holding at
  least one operation with `setup_work_offset_probe: true` writes conditional
  project version `SETUP_PROBE_PROJECT_VERSION = 110` (`crates/app/src/project/setup_probe_wire.rs`),
  standing above every other conditional step (newest on `main` at the merge:
  `THREAD_CALLOUT_PROJECT_VERSION = 109`, `#6374`). Older readers
  supporting up to v109 reject v110 with `ProjectError::UnsupportedVersion`
  instead of silently ignoring the unknown key, dropping the probe binding on
  resave, and posting mismatched `G10` writes without warnings. Legacy and
  user-created probe projects without `setup_work_offset_probe: true` keep
  their existing project version (`88`, or whichever other conditional step
  applies). `setup_probe_wire::check` also rejects corrupt files where
  `setup_work_offset_probe: true` sits on a non-`Probe` operation or lacks a
  `G54..G59` (`0..=5`) `set_wcs`. `SetSetupWorkOffset` updates that setup's
  probe op's `set_wcs` in the same undo step (dropping its stamp so an
  already-generated op reads `Stale` until regenerated) and refuses a pick
  above G59 while setup probing is enabled. `EditOperationParams` refuses
  editing `set_wcs` directly on a setup probe op, `SetOperationSetup` refuses
  moving it across setups, and `posting::gated_ops` refuses posting if a
  setup probe op's `set_wcs` ever disagrees with its setup's `wcs_slot`.
- Separating setup-managed vs. user-created probes: `find_setup_probe`
  matches only operations with `OperationMeta::setup_work_offset_probe ==
  true`. User-created `Probe { set_wcs: Some(_), .. }` operations (including
  catalog `probing/probe-face`) never trigger "already has a probe" and are
  never deleted when disabling the toggle.
- MCP module placement: `set_setup_probe_work_offset` lives in its own
  `crates/app/src/mcp/setup_probe_tools.rs` module rather than growing
  `setup_tools.rs` (already past 400 lines).

**Why.** Hard-coding `clearance_z: Height::fixed(10.0)` and
`target: [0, 0, 0]` blocked posting on plain box stocks (whose bottom is
Z=0), and copying `set_wcs` once at creation silently emitted `G10 L2 P<old>`
into the wrong work offset if `SetSetupWorkOffset` later changed the setup.
Using `OperationMeta::setup_work_offset_probe` avoids breaking or deleting
existing projects' user-made probe operations while giving `SetSetupWorkOffset`
an unambiguous operation to keep in sync.

**What was considered and dropped.**

- The top centre of the stock bounding box
  (`model::anchor_point(&stock_box, [1, 1, 2])`) as the target: dropped
  (BLOCKER of the review of #6792) because the box top is not the stock
  surface. Over a stock whose centre is lower than its box top, or has a
  hole there, the probe would get a wrong Z (probing air) and nothing would
  refuse. The target takes Z from the real surface and refuses when there
  is none.
- Matching any `OpParams::Probe { set_wcs: Some(_), .. }` in `find_setup_probe`
  and documenting the takeover: dropped because turning off the checkbox on
  an existing project such as `probing/probe-face` would delete a user's
  hand-built probe operation.
- Saving `setup_work_offset_probe: true` at unconditional `PROJECT_VERSION` (88):
  dropped because a pre-PR v88 reader accepts the file, drops the unknown
  field, and on resave/reopen `SetSetupWorkOffset` leaves `set_wcs` out of sync
  so Fanuc posts `G57` + `G10 L2 P3` (G56) silently without warnings. Stepping
  conditionally to v110 makes older readers reject the file safely while leaving
  legacy and user-probe files at their existing version.
- Deriving `set_wcs` only at post time without updating `OpParams::Probe`:
  dropped because the operation inspector and `get_job` would display a
  stale `set_wcs` after `SetSetupWorkOffset`, and `generate` would keep the
  old stamp and report nothing to regenerate.
- Keeping `Probe` parameters fixed at `[0, 0, 0]` / `Z10` and requiring
  manual `edit_operation` before posting: dropped because enabling the setup
  checkbox must yield a valid, postable probing step out of the box.

**What it would cost to change later.** Removing `setup_work_offset_probe`
is localized to `OperationMeta`, `OperationDto`, `setup_probe_wire.rs`,
`setup_probe.rs`, `setup_wcs.rs`, `edit.rs`, `setup_op.rs`, and `posting.rs`
(if `PROJECT_VERSION` later moves past 88, the compile-time assert in
`setup_probe_wire.rs` requires mapping the step again).
Changing the default probe pattern (e.g. a corner or boss probe) only requires
updating `SetSetupProbeWorkOffset::new` and any tests asserting default
parameters.

**Renumbered to v110 at the takeover merge of `main` `7610d3063e`
(2026-12-24, order of the maintainer session).**

- Chosen: `SETUP_PROBE_PROJECT_VERSION = 110`, wired above every other
  conditional step. The step moved `103` -> `104` (collision with `#7882`'s
  contour-tab step) -> `105` (the author's renumber at `d19fca7c7d`) -> `110`
  (this merge).
- Why: `main` merged `#4095` (v108, deep pecking) and `#6374` (v109, thread
  callouts). `docs/decisions/4095-drill-deep-peck.md` and
  `crates/app/src/project/deep_peck_version.rs` record v105 as taken by
  `#7907`, v106 by `#8037` and v107 by `#4095`'s UI branch. The step must
  stand above the newest version on `main` (v109) and must not reuse a taken
  number.
- Dropped: keeping `105`. `#7907` takes v105, and v105 sits below `main`'s
  v108 and v109, so an older reader would accept such a file and drop the key.
