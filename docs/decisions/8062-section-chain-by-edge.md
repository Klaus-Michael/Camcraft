## #8062 - A closed solid whose outlines nearly touch is sectioned by its mesh edges

**What was decided.** The slicer joins chord ends by position, on a key of
1e-6 mm. When that key says "non-manifold", and `closed_solids` proves the
mesh to be closed outward solids, a solid that the key refuses on its own is
now chained by the mesh edges that it crosses (`slice_by_edge.rs`). The
region is built from the outlines as the facets wind them. They must wind once
about the material and not at all about the rest: no part may be inside out,
and the region's area must agree with the area that the winding gives, both
to within the rounding of the outline. Each other refusal stays: an open mesh, mixed or inward winding, a
cavity shell beside the contact, solids welded along a shared edge, and a
shell that overlaps itself.

The proof welds corners up to 1e-4 mm apart. That weld only says which facets
share an edge. The points of the outline come from each facet's own corners,
as on the way by position. The refusal stays where the weld takes a corner
over the plane, and where the two facets of an edge put its point more than
1e-4 mm apart.

**Why.**
- The mesh is sound. Two steep blocks on a flat floor whose feet share a
  corner have outlines that part by `dz * run / rise`. The pocket reads the
  floor at 1e-6, 2e-6 and 3e-6 mm over it, where the outlines of the
  issue's relief are 1e-7 to 3e-7 mm apart. Both points round to one key,
  four chords meet there, and all three probes fail.
- On a closed mesh that uses each edge once each way, each crossed edge ends
  one chord and starts one chord. No distance is part of that, so no wall is
  too steep for it.
- The way by position runs first, as before. Only a section that was refused
  can change. A caller that tries again at a second plane (`material_above`,
  1e-6 mm higher) now keeps the section of its first plane where that one was
  refused before.
- The winding, not the nesting, says which side is material. A pit behind a
  knife-edge ridge has corners on the plate's own outline, and a nesting
  count can then read the pit as a second plate.

**What it accepts that was refused before.** A closed shell that touches
itself along a line without a shared mesh edge now sections as the two parts
that touch. That is its exact section, and two separate solids in that
contact already sectioned as their union (#1407). A wall thinner than the
1e-6 mm grid vanishes from the section, as it does on the way by position.

**Why two checks.** The sum of winding number times area is the region's area
when each part counts once. By itself that is not proof: an overlap counts
once too often, and an inside-out part, which counts as negative, can make up
for it. So an inside-out part is refused first. With none, each part counts at
least once, and the sum agrees only where each counts exactly once. A test
holds the shell that is built to balance (127.98 mm2 without the first check).

**Which way `material_above` moves.** It tries planes 1e-6, 2e-6 and 3e-6 mm
over the level and takes the first that sections. Where its first plane was
refused before, it now answers from there, 1e-6 or 2e-6 mm lower. Measured on
random reliefs, 20,000 as they are and 20,000 upside down, old against new:

| | Both answer | Differ | Gained, at most | Lost, at most |
|---|---|---|---|---|
| walls that lean in | 17,665 | 5,872 | 4.4e-4 mm2 | 7.3e-7 mm2, less than 2e-6 mm sideways: rounding |
| undercut walls, `material_above` | 15,432 | 49 | 0 beyond rounding | 9.3e-5 mm2 |
| undercut walls, `material_overhead` | 15,432 | 49 | 0 beyond rounding | 0 |

- Where walls lean in, the lower plane cuts more material: the safe way.
- Under an undercut, the lower plane cuts less. That is the model's own shape
  1e-6 mm nearer to the level that was asked for, and it is the plane that
  answers already on each undercut whose outlines do not nearly touch.
- `material_overhead`, the islands law of the 3D levels, adds the shadow of
  every overhanging face over the level, so it loses nothing. Callers that
  read the plain section see the smaller one: verify, the automatic contour,
  corner relief, the area of a sketch pocket and nesting.
- No answer was lost: each level that main answers is still answered.

**Considered and dropped.**
- Split a point with four chords by the direction of the chords. It pairs by
  angle, a wrong pair is a wrong island, and it needs the same proof first.
- More probes, higher over the floor (1e-5, 1e-4, 1e-3 mm). The diff is
  smaller, but a wall that is steep enough still fails, an island lower than
  the probe is lost, and callers that slice at their own plane keep the
  fault.
- Take the outline from the welded corners. A corner that the weld moves over
  the plane gives a wrong outline: with a needle's tip 5e-5 mm over a floor
  corner, 186.79 mm2 for 115.48. A test pins it, and one pins its mirror
  under a top face.
- A finer key. It moves every section that works today, and a steeper wall
  still fails.

**Not changed.** A cavity shell in the same mesh as a near contact keeps the
refusal, because `closed_solids` takes outward shells only. The text of the
refusal is unchanged: it now reaches only a mesh that is not proved sound.

**Cost in time.** A plane that needs this takes a little under twice as long
as its refusal did. Release build, busy machine: 0.47 s for 0.26 s on 161,600
facets, 2.2 s for 1.2 s on 643,200. (Between the levels, where the way by
position reads the plane, the same 643,200 facets take 8.7 s, before and
after.) A job that stopped at its first refused level now pays it at each such
level.

**Cost to change later.** Low. One call in `slice_bodies::union_section`;
without it each such section is refused again.
