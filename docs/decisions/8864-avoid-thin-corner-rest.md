## #8864 - 2D Contour beside a "Do not touch" item: a rest down to 0.02 mm thick is stepped down

**What was decided.** The check for standing stock (#8397) reads the tool
disc 0.02 mm inside the tool radius. Before, it read 0.05 mm inside. A later
piece that cuts a rest more than 0.02 mm thick, and more than one stepdown
high, is cut one stepdown at a time.

**Why.** The first level rounds the corners of the whole ring. In the input
of the issue, one corner has room for an arc of 0.375 mm only. Its rest is
0.05 mm thick, and the old check could not see it. The open piece of the next
level runs to the sharp point and cut that rest 8 to 12 mm deep with a
stepdown of 4 mm. The reviews measure the depth 0.02 mm inside the radius, so
the planner and the reviews now use the same value.

**The size of the defect.** The rest is thin: with the grid read 0.045 mm
inside the radius, the depth is 4.0 mm in all four rows of the issue. A rest
thinner than 0.02 mm is still not seen.

**Cost.** The input of the issue gets 17 to 44 % more feed length, because
the full piece is cut again. A round wall gets no extra pass at the default
tolerance of 0.01 mm. At a tolerance of 0.03 mm, a coarse outline of 48
points can get extra passes (212 mm became 322 mm in the worst reading),
because two levels fit their arcs differently by more than 0.02 mm.

**Dropped.** To round the corner of the open piece as the level above did:
the item can block that arc, and then the deep cut comes back. To step down
only near the corner: it needs its own entry and exit in the corner. A note
in place of the passes: the part can be cut within the stepdown. No change,
because the rest is thin: the issue asks for a feed within one stepdown or a
refusal.

**Saved projects.** A 2D Contour that has a "Do not touch" item takes a new
scoped salt in its stamp (`stamp_salts.rs`), as for #8397, #8499 and #8529.
Its saved path reads Stale one time and does not post until it is generated
again.

**Cost to change later.** Low. One constant in `contour_avoid_stock.rs`. A
change of it needs a new salt.
