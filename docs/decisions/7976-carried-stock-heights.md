## #7976 - Tilted heights and rotary stock radii read the carried stock

**Decided.**
- `operation::tilt_heights::fold_height`, `OpFrame::height_z_local` and `operation::radial_heights` read `setup_stock::effective_stock_facets` (#7741). A `FromPrevious` setup thus measures its heights on the stock that it takes, not on the block that `CreateSetup` copied into it.
- The clearance advice (`operation::clearance_stock::creation_advice`) reads the same facets. It had the same read of the copied block.
- A refused carry gives no tilted height. For a rotary operation, a refused carry or an origin setup with no stock is returned as the refusal text at both resolution and command creation, also when no height reads the stock OD.

**Why.** The upright resolve already reads the carried stock (`effective_stock_aabb`). A tilted operation got its clearance plane from the old copy, and the post refused a legal program. With a refused carry, the part radius alone would be the floor of the rotary rapids, and that floor can be inside the bar.

**Considered and dropped.** The eight corners of `effective_stock_aabb` as the tilted stock: a round or model stock would read too high along the tool axis.

**Cost to change later.** Small: four calls of one function.
