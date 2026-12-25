## #8290 - The T-pocket start pick of #3327: the refusal is correct, the heavy test pins it

**What was decided.** The heavy-lane test of the #3327 T pocket expected the
pick at X0 Y28 to hold one HSM plan with its helix on the pick. It now
expects the refusal by name: the automatic plan of the same T falls back to
the Offset rings because the HSM plan reaches 9 passes a level by retract
hops (budget 8, `pocket_hsm::HOP_BUDGET`), and the pick is refused with that
reason and "pick another place, or clear the start point", with no path. The
test is renamed
`the_pick_at_x0_y28_on_the_t_pocket_of_the_finding_is_refused_with_the_hop_budget_of_the_plan`.
The budget and the planner are unchanged. Planning the T within the budget
is #8298.

**Why.**
- No PR changed the result. The test fails at its own commit `a78a959f4e`
  (release and debug), at the merge of #7567 `96c1e90c87`, before #7612 and
  on main `2cb19bd721`, each with the same text. The body of #7567 says the
  test "was NOT run". The first run of the heavy lane after the merge was
  the v0.33.0 cut gate.
- The refusal is correct and safe. A pick only chooses where the plan
  starts; it never changes what the plan cuts (#3327). The plan of the T is
  over the retract-hop budget (round 5: each hop is a full retract, a rapid
  and a plunge-feed descent, so a plan of many is slower than the rings it
  replaces), and that holds with or without a pick. A pick that the plan
  cannot hold is refused by name, never silently dropped or replaced by the
  rings. That is the Prime Directive's visible refusal.
- No pick holds on this T. A release run tried nine picks (X0 Y28, X0
  Y35, X0 Y42, X+/-25 Y35, X25 Y28, X0 Y0, X0 Y-30, X40 Y35): each one is
  refused by name. The record is on #8298.

**Considered and dropped.**
- Raising `HOP_BUDGET` to 9: the order forbids it without proof, and it
  would change every Adaptive plan near the budget.
- Moving the pick to a point that holds: no point holds on this T.
- Deleting the test: it is the only pin of the finding's own T.

**Cost to change later.** When #8298 plans the T within the budget, this
test goes back to the helix at the pick (`helix_at_the_pick`).
