## #8610 - A 3D Pocket descent starts over the stock that stands now, at the stepdown

**What was decided:** One rule for each descent of the 3-D ladder where the run knows its stock (a rest leg, or a program mask): a descent starts over the stock that stands **now**, and a straight feed takes at most one stepdown of it.

- `machining3d/rest_standing.rs` (`StockNow`) holds the stock before the operation, less the moves that the ladder already posted. It uses the same simulation as the rest leg. It is cut only when a descent finds the first stock in its way.
- A helix and a zig-zag ramp start at the top of the stock under their whole sweep, at their own pitch or angle. A diagonal ramp or an arc that would start under that stock stands down to a helix, then to the zig-zag.
- Where a straight plunge would take more than one stepdown, the helix comes first, then the zig-zag. If none fits, a centre-cutting tool goes down in steps of one stepdown, with a full lift between the steps, and a note names it. A tool that is not centre-cutting is refused by name (`DEEP_PLUNGE_REFUSAL`).

**Why:** After an adaptive rough, the rest levels drop thin stock in an inside corner. A lower level then used the plane of the level above as the material top, and went through the stock with a rapid. #8610 asks that the operation goes down "at its stepdown", or refuses the area by name.

**Considered and dropped:**

- The height from the stock before the operation (the first version of this PR). Each level raised again over stock that the operation had already cut, and the shipped example `3d/rest` changed.
- One straight feed from the standing top. It took 5 to 6 mm at a stepdown of 1 to 1.5 mm.
- A refusal for each tool where no helix or ramp fits. The job of #8610 itself would then give no program.
- The tool disc with no margin. A column reads the stock at its centre, so a sliver of 0.02 mm that the rough left on the wall was not seen, and `RapidInStock` held the post. A column that only the rim meets is read too. It stands until a posted move cuts it at that point, so the wall that a ring rides raises no second descent.

**Known limit:** The rough can leave a cusp of about 0.02 mm between the column centres of the stock before the operation. A plunge whose rim alone meets such a cusp can take more than one stepdown of it. The grid does not show it. `acquit_plunge_by_prior` (#7281), which the app runs after `verify`, reads the stock at the same resolution and gives no finding. The pinning test reads the plunges in that way. It reads the rapids with no such second reading.

**Cost to change:** Low. The rule is in `rest_standing.rs`. A run with no known stock reads nothing and is unchanged.

**Pin:** `a_rest_rough_plunge_into_stock_the_setups_rough_left_is_still_named` reads the generated rest moves. The entry through the stock the rough left is a helix. Each half-turn drops at most one stepdown, and the axial plunge that still ends at Z 13.73 takes at most one stepdown below the floor that helix left. The same test gives `verify` a hand-made plunge that still bites more than one stepdown of uncut stock, so the naming law stays tested when that generated plunge no longer does.
