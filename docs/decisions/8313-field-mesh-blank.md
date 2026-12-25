## #8313 - the field read-back of a mesh stock clips its volume to the mesh's box

**Recommended default, taken unattended** (AGENTS.md "Autonomous Work
Law"). The review of PR #8302 (NIT 3) named this gap; the fix shape
below is the worker's recommendation. The maintainer can overturn it.

**What was decided.** The #8289 record gave the field arm's box stock
the declared blank and left the mesh arm out of scope (`FieldBody::mesh`
kept `blank: None`). For a closed mesh stock the column arm's
`Body::on_mesh` builds a `History` over the mesh's own bounds, so its
`volume` clips the boundary columns to the mesh's XY box. The field
read-back had no box and read every standing column at the full
`cell*cell`: a closed 20.3 x 12.3 x 7.3 mesh on the 0.5 cell read
1870.625 mm3 on the field and 1822.737 mm3 on the column engine.

`FieldBody::mesh` now sets its blank from `carry_bounds::mesh_blank`:
the facets' XY bounds, given only when `FixtureMesh::build` takes the
facets - the same condition under which `Body::on_mesh` gives the column
arm its history. The blank then rides `carry` and reaches `volume` by
the #8289 path; no other reading uses it.

**Why this shape.** Parity by construction with the column arm: the same
box, under the same condition, read by the same `volume` clip. The fix
sits in the sim constructor, so every caller of `FieldBody::mesh` gets
it, not only the app's `first_field`. The column arm is not changed: no
shipped reading moves (a release build uses the column engine).

**Considered and dropped.**

1. Pass the box from the app (`first_field`, as the box arm does with
   `dex.blank_xy()`). Dropped: the mesh grid (`Dexel::from_facets`) has
   no `History`, so `blank_xy` is `None` there; the app would have to
   compute the box itself, away from the constructor that holds the
   facets.
2. Drop the `FixtureMesh::build` condition. Dropped: where the column
   arm keeps no history (a mesh `FixtureMesh` refuses, for example past
   `MAX_MESH_TRIS`), the field would clip and the column would not, so
   the engines would disagree again. No test reaches that case cheaply;
   the condition is kept for parity, not proven by a pin.

**Cost to change later.** One function and one field assignment. A later
issue that gives the field arm a real `History` drops both, as the #8289
record says for the box.

Provenance: our own fix over our own two stock engines; the box is the
column arm's existing `on_mesh` law.
