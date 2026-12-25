## #8488 - the caches of the face map read the facets in their order

**Chosen.** The two content caches that keep a face map
(`model::features_of_local` and `pick::graph_cache`) use a new key,
`model/facet_key.rs`: each coordinate of each facet, in order. The old key,
`feature::digest_of`, sorts the facets and the corners of each facet.

**Why.** A `Features` and a pick graph name facets by position. The same
triangles in another order had the same key and got the map of the first mesh.
"Do not touch" then protected other facets than the picked face, with no note.
Each reader of a face's facets had the same fault: the 3D Finish, the 3D
Pocket and the Rotary Parallel on picked faces, the probe pick and a click in
the view.

**Dropped.**
- To build the features again in each reader, as the name follow does since
  #3915: each new reader could forget it.
- To put the facets of a cached entry in the new order: more code than a new
  analysis, and an import is rare.
- To change `digest_of`: it says "the same content", and its test holds that.

**Moved readings.** The face ids do not move, so each stored pick stands. A 3D
Finish, 3D Pocket or Rotary Parallel on picked faces, and each operation with
a "Do not touch" face, reads Stale once (`stamp_8488`): a saved path does not
say which map it was made with.

**Not covered.** A probe pick writes its numbers into the operation when it is
made. A pick that was made with a wrong map keeps its numbers.

The same is true for each command that stores a result of picked faces: the
alignment of a setup to a face or a cylinder (`pick/align.rs`, `pick/roles.rs`,
`pick/cylinder.rs`), the work origin on a picked face (`vertex_pick.rs` of the
UI) and the electrode from faces (`operation/sinker_faces.rs`). If the model
was imported again before this fix, with its triangles in another order, the
stored numbers can be wrong, and no Stale mark says so. Do such a step again.

**Cost to change later.** Low: one key, one salt.
