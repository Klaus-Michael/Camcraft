## #8182 - V2 2D Contour: the None, Linear, Tangential and Perpendicular leads

**What was decided.**

1. The finish stage of the path kernel gets three lead kinds next to Arc,
   S and Line (#7779): `Along` (one straight line along the lap: in from
   behind its start, out ahead of its end), `Half` (a tangent half circle
   in and out) and `Plunge` (no lead: the lap's own start and end).
   `LeadOut::of` gives the lead out that matches each lead in. The stage
   proves each one as it proves the others: the lead stays in the lap area
   and meets the rest bound, or the start is not taken; when no start fits,
   `FINISH_NO_LINE_LEAD` (Line, Along) or `FINISH_NO_LEAD` names it. A lead
   whose start is not in the swept region names no plunge, as before.
2. V2 2D Contour maps the operation's lead onto them, as the old planner
   draws each one (`arc_leads.rs`): Perpendicular = Line, Linear = Along,
   Tangential = Half, Arc = Arc, None = Plunge. A Perpendicular or Linear
   lead of length 0 is no lead, as the old planner reads it.
3. No lead and the Linear lead start on the wall. Where the clearing left
   the leave there, the start is not in cleared material: V2 refuses by
   name ("cannot enter by no lead / the Linear lead ... choose the
   Perpendicular, Arc or Tangential lead"). Where an earlier operation cut
   the wall to size (leave 0), they plan. Along a round wall the Linear
   lead leaves the lap area, and the finish stage refuses it by name.
4. In computer, the straight leads and no lead are programmed as lines
   (`contour_v2_comp::lines`): the lead in, the half edge to the first
   corner, the fitted lap, the half edge back and the lead out, each line
   that has a length. In control and Wear keep the #7779 span (Perpendicular
   only).
5. The Lead in / Lead out approach settings (lead-out shape, extensions,
   overlap, lead height, lead feed, ramp, helix, arc ramp, predrilled
   entry, approach distance, feed start, rapid at the stock top, entry
   feeds, engagement limit, axis start, level lead-out arc) stay refused by
   name. Each one needs a stage that the kernel does not have yet (the
   entry stage on the contour recipe, a lift or a feed on the finish lap, a
   lead out of its own shape) and is its own shared-stage change (**Path
   kernel on main**: one issue, one stage). They, and compensation with
   each lead, are #8310.

**Why.** The issue asks for each lead to plan, or to keep a refusal by name
with a reason. A lead that plunges into the leave would enter where nothing
is proved cleared, so V2 refuses it there instead of copying the old
planner's plunge. The approach settings are many stages, not one.

**Considered and dropped.** Making the Tangential lead an Arc with a sweep
of pi and no new kind: the lead out would then be the recipe's short arc,
not the half circle of the old planner. Planning no lead and the Linear lead
in the leave as the old planner does: no law proves that plunge.

**Cost to change later.** A new kind is one arm in `finish/lead.rs` and one
in `LeadOut::of`. Planning the approach settings is one issue per stage.

**Corrects** `docs/decisions/7777-v2-contour-leads.md`, which says the finish
stage proves the Arc and the S lead only: the Line lead came with #7779.
