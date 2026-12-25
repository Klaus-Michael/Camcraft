# #7753 - DIST_GEOMETRY refusals of the distance field

## Causes

Two causes explain the refusals that were examined. In both, an arc kept a
part that is not on the front, and `branches::chain` refused its end. The
refusal was right. Both are in `distance/fronts.rs`, `arcs`: the rival test
`o.d + |o m| < rho - eps` cannot see a gain below `eps`, and `eps` was
1e-9 of rho.

1. The arc about a reflex vertex ran past the shadow ray of its parent, into
   ground that the parent sees. The gain there is of the second order in the
   angle: about 1.4e-8 mm at 5.6e-4 rad, against `eps` = 2.2e-8 mm. The end
   was 1e-6 to 4e-4 mm from the arc of the parent. All 10 examined entry
   points of the two pockets of the issue had this cause.
2. An arc ran past its cut with the arc of a root that is not its parent (two
   islands). The gain was 6.9e-8 mm, against `eps` = 8.9e-8 mm. The arcs
   meet at 0.116 rad, so the ends were 2.07e-6 mm apart, above `JOIN_TOL`
   (1e-6 mm). One entry point of 40 on a rectangle with two round islands.

## Chosen

- Cause 1: an arc about a reflex vertex keeps a point `m` only if the path
  parent - vertex - `m` turns toward the wall at the vertex (`wraps`). This is
  the condition of a taut path. It is exact and it has no tolerance.
- Cause 2: `REL_EPS` goes from 1e-9 to 1e-12. This is the stricter value: a
  shorter rival wins sooner. It is still about 1000 times the rounding of a
  length of 100 mm. If rounding ever drops a part at a true tie, an end has no
  mate and the stage refuses. It does not give a wrong field.
- The law `distance_island` checks the fields against the closed form of a
  shortest path around one circle (0.001 mm) and against the fast-marching
  grid (two islands: the grid only). The grid gets 0.4 mm: its error in the
  shadow of an island is of the first order in its spacing (0.36 mm at 0.1,
  0.17 mm at 0.05).

## Dropped

- A larger `REL_EPS`: it makes the blind zone of the rival test larger.
- A larger `JOIN_TOL` or wall tolerance in `chain`: it joins a piece that is
  not a part of the front.
- `REL_EPS` alone for cause 1: a small enough angle stays below every margin.

## Refusal counts

Step 1.6, first front 4.0, tool radius 4, leave 0.2. `DIST_GEOMETRY` only.

| Pocket | Entry points | Before | After |
|---|---|---|---|
| circle R50, island R15 at (0, 5), left of the island | 60 | 14 | 0 |
| rectangle 100 x 80, island R10 at (0, 8), left of the island | 60 | 18 | 0 |
| rectangle 100 x 80, two round islands | 40 | 1 | 0 |

The audit of the issue gave 15 and 12 for its own random points. No
`DIST_GEOMETRY` in 40 entry points each of: the round pocket at step 0.7, an
island R9 at (11.3, -7.9), a T pocket with a round island, and a rectangle
with a square island.

## Open questions

- The two-island pocket gives `DIST_TOO_MANY` from 5 of 40 entry points. That
  is the work bound `MAX_DIST_WORK`, which already waits for the maintainer
  (`docs/decisions/4895-b1-distance-field.md`). This change does not touch it.
