## #3325 - Circular: start and exit points seat the rings

**Decided:**
- A pick is a ray from the circle's centre. Only its X and Y are read.
  The path says so when a pick states a Z.
- The start ray seats the first ring of the pass order. Each next ring
  starts on the opposite ray, so the tangent links between rings (#5872)
  stay as they are.
- The last ring cuts its full turn, then runs on in the cut direction to the
  exit ray, on the last level only. A ring that already ends on that ray
  gets no extra arc. An exit pick alone keeps the automatic start rays.
- A ray is seated on the 512-step vertex grid of the cutter-centre disk, so
  each ring vertex stays a vertex of the disk that certifies the dives and
  links. The seat error is at most 0.35 degrees.
- Refused by name: a point that is not finite, a point at the centre, a
  point outside the circle, a pick on a vault Circular, a pick on a tilted
  (3+2) Circular. A pick never overrides the entry, link, gouge or
  withdrawal checks.
- No pick is the old path, byte for byte (`circular` calls `circular_picked`
  with no pick).
- Source: the design probe of comment 7650190884 on #3325.

**Why:** A pick is a wish. A ray needs no reach test: the ring that the
pass order gives is the only ring that can hold it, and every move still
passes the old checks.

**Dropped:**
- A reach limit between the pick and the ring (as the 2D Offset has): a
  ray from the centre has no distance to hold.
- The run-on on every level: only the last level ends at the exit.
- Vault picks: its rings are cut one by one; a later slice.
- Free angles off the vertex grid: they would stand off the disk that
  certifies the dives.

**Cost to change later:** One new motion module (`circular_picks`), one
parameter on the flat walk. A vault slice adds a seat to the ring loop of
the vault branch.
