## #8902 - A ring links to the ring before it only when that ring was cut

- **What was decided**: In a 2D Contour beside a "Do not touch" item, a ring counts as "a ring after another ring" only when a ring or a piece was cut on the same level before it. The emitter reads this from the cuts that it posted on the level (`prior_at_z` in `contour_avoid_emit.rs`), not from the schedule. Else the ring gets the level change, as the first ring of a level does.
- **Why**: The schedule also lists the rings that the item blocks fully. The second ring then got the pass link's dive from the second level on. That dive goes to the level, and it cut the ridge that the vertical lead-in height of the level above left under the lead-in: 6.597 mm at a stepdown of 4 mm.
- **Effect on a refusal**: with the pass link Keep down, the same contour was refused, because "the keep-down ring-to-ring dive has no opened column". There is no ring to keep down from, so the ring now gets the level change, and the contour generates. The pins measure it: no feed is deeper than one stepdown, and no rapid touches stock.
- **Considered and dropped**:
  1. Let the pass link's dive stop at the lead-in height - it changes each contour of two rings with a height, also those that are correct now.
  2. Remove the height where an item can block a ring - which ring is blocked needs the whole plan, and the height is what the user asked for.
- **Not changed**: a contour where the ring before is cut, also in pieces.
- **Cost to change later**: one line, and the salt `camcraft-contour-blocked-ring-lead-height-8902`, which makes each saved 2D Contour with an item and a lead-in height read Stale one time.
