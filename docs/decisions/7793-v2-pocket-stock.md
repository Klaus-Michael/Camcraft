## #7793 - V2 2D Pocket: stock to leave, floor stock and stock above Top of Part

**Decided.** Under DEBUGGING V2 PATHS, 2D Pocket leaves the stock to leave on
the walls and the floor stock on the floor, and plans its levels from the
true stock top where the stock stands over Top of Part. 2D Adaptive keeps
its refusals (#7802).

| Option | V2 | How |
|---|---|---|
| Stock to leave | planned | The walls are moved in by it (`Region::offset`), and the recipe keeps the tool disc off those walls: the tool centre stays the tool radius plus the stock from the wall, and the finish lap comes to that. `PocketParams::validate` refuses a negative one; walls that the stock fills are refused by name. |
| Floor stock | planned | The resolved bottom of the job (`job.hl`, as for the old planner) already stands the floor stock over Bottom of Part: only the refusal is gone. |
| Stock above Top of Part | planned | The ladder starts at the stock top of the job (`Approach::stock_top`, the highest stock in the frame of the parameters) instead of Top of Part, so no level takes more than one stepdown of stock. `PocketParams::validate` refuses a clearance or retract plane under that top by name. |

- The stock top is the highest stock of the job, not the stock over the
  pocket only: where the stock is lower over the pocket, the first level can
  cut air. It never cuts more than one stepdown.

**Audit fixes (#7957, audit 7905559321).**
- The one-outline and island guards run on the walls before the move by
  the stock to leave, and again after it: the move can drop a second
  pocket, join an island to the wall, or split a pocket at a waist. Each
  is refused by name; none is planned without a word.
- The authored cut window (Top of Part over Bottom of Part) is checked
  before the ladder is raised to the stock top, as the old planner checks
  it. A bottom read from a stock that was raised later is refused, not cut
  above the part.

**Dropped.** Adding the floor stock to the bottom in the adapter: the
resolved bottom already has it, and the first try left it twice (the law
read 3.6 for 3.3). A finish allowance on the floor of the recipe: the
pocket floor is flat, and its last level is the floor.

**Laws.**
- `machining2d::pocket_v2::tests::the_stock_to_leave_stays_on_the_wall`: no
  cut nearer the wall than the tool radius and 0.5 mm; the lap comes to it;
  a negative stock to leave is refused. Mutation: without the moved walls,
  red.
- `view_prefs::planner_compare::pocket::stock::v2_pocket_leaves_the_stock_to_leave_and_the_floor_stock`:
  0.5 mm on the wall, 0.3 mm on the floor; no cut into them, no stock
  inside them; the old planner plans the job.
- `view_prefs::planner_compare::pocket::stock::v2_pocket_plans_its_levels_from_the_true_stock_top`:
  stock 2 mm over the top; the first level within one stepdown of the stock
  top, one stepdown at a time; no rapid under the stock top; each level
  comes to the wall; the old planner plans the job. Mutation: with the ladder
  from Top of Part, both app laws red.

- `machining2d::pocket_v2::tests::the_stock_to_leave_hides_no_pocket_and_no_island`:
  a second pocket, an island 3 mm from the wall, and a 2 mm waist, each
  with 2.5 mm of stock to leave, are refused by name. Mutations: without
  the guard before the move, or the guard after it, red.
- `view_prefs::planner_compare::pocket::stock::v2_pocket_refuses_a_window_upside_down_under_raised_stock`:
  V2 and the old planner refuse it. Mutation: without the window check, red.
- `view_prefs::planner_compare::pocket::stock::v2_pocket_refuses_a_plane_under_the_stock_top`:
  a clearance or retract plane under the stock top is refused by name.

**Cost to change later.** Low: two lines of the adapter and one of the
motion planner.

**Merge with the stamp of #8181.** V2 now plans a pocket that leaves stock, so
its v1 path reads Stale under V2, as for each pocket that V2 plans. The setups
that rough with the old planner beside a V2 Contour (`planner_compare`,
`planner_compare::outside`, `mcp_planner`, `v2_mark`) now rough conventional,
which V2 refuses (#7795), so that their v1 path stays current. Pinned by
`a_v1_roughing_that_v2_refuses_stays_current_under_v2`. A roughing that V2
refuses for its outline only (islands, #7791) reads Stale too: the stamp reads
the settings, not the outline. It is held at the post, and it is generated
again with DEBUGGING V2 PATHS off, or with conventional milling.
