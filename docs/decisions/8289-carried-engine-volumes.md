## #8289 - the field read-back clips its volume to the declared blank

**Recommended default, taken unattended** (AGENTS.md "Autonomous Work
Law"). The 0.33.0 release gate (run 51195526570, 2026-12-22) is the
record that named this issue; the fix shape below is the worker's
recommendation. The maintainer can overturn it.

**What was decided.** PR #7614 (merge `aedee99c62`, issue #7608
"side-turn-overhang-bounds") changed `Body::volume` from the plain
`cell*cell` to `self.cell_area(k, history_xy_bounds())`: the column arm
clips its boundary columns to the declared stock's `History` blank, so
a lattice that overhangs the blank reads the blank's volume. The field
arm's read-back builds its `Dexel` with `Dexel::from_grid` (history:
`None`), so every standing column read the full `cell*cell`, and the
field over-reported wherever the lattice overhangs the blank (five
Verify cases; e.g. `volume 140000.000000 vs field 140350.218750`).

The fix threads the blank as data, and only `volume` reads it:

- `Dexel::blank_xy` (`carry_bounds.rs`) reads the finite, ordered XY
  bounds of a grid's `History` blank.
- `FieldBody` carries `blank: Option<(f64, f64, f64, f64)>`, set by
  `with_blank` where the app builds the field from the source grid
  (`stock_sim_held.rs`, `first_field` - the same `History` the column
  arm clips to), and transformed by `carry` like the lattice
  (`image_box`, `carry_bounds.rs`).
- `Body.blank_xy` (`carry.rs`) is assigned by `FieldBody::body` and
  consumed only by `volume`: `history_xy_bounds().or(self.blank_xy)`.
  `Body::carry` transforms it like the history does.

**Why this shape.** Parity by construction: both arms clip to the same
box, read from the same source grid's `History`. No `History` is
attached to the read-back `Dexel`, so `carried_top_in_disk`,
`material_spans_at`, `exact_side` and `exact_lattice` keep their
current behaviour on field bodies. `bounds` is not changed: the
agreement test's bounds surface compares block-clamped bounds from
`carried_stock_body` (engine-independent), and `volume` was the only
reading the issue named. The mesh arm (`FieldBody::mesh`) keeps
`blank: None` - out of scope: the failing Verify docs are box stock.

**Considered and dropped.**

1. Attach a synthesized inactive `History` to the read-back `Dexel`.
   Dropped: `carried_top_in_disk` (`carry_exact.rs`) fires on ANY
   history with finite bounds, whatever its `active` flag, so with
   empty cuts it would return the blank top for every covered column
   instead of the post-cut column top - a regression on the verify
   prior surface that the agreement test would flag on all five docs.
2. Change the test's expected volumes. Forbidden (the release-gate
   order: never re-record a golden or loosen a check to get green),
   and wrong: the column arm's readings are the correct ones.
3. Clip in `bounds` or `cell_area` instead of `volume`. Dropped:
   `bounds` feeds the carry clip and the verify surface above; the
   issue named the volume reading, and a volume-only scope keeps the
   change provable.

**Cost to change later.** The blank rides `FieldBody` and `Body` as a
plain field. A later issue that gives the field arm a real `History`
can drop `blank_xy` and let `history_xy_bounds` win: the `.or` order
in `volume` already prefers the history.

Provenance: our own fix over our own two stock engines; the clip
arithmetic is the column arm's existing `cell_area` law.