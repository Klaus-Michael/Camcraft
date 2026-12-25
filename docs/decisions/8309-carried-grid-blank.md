## #8309 - the blank of a carried grid is refused, not read in another frame

**Decided.** `Dexel::blank_xy` returns `None` when the grid's `History`
frame is not the identity, instead of reading `lo` and `hi` raw. The doc
comment names the refusal and its safe side. A pinning test reads the
blank on an identity frame and the refusal on a carried one
(`blank_xy_is_refused_when_the_history_frame_is_not_the_identity`). The
second follow-up pins `Body::carry`: the read-back body carries the blank
through every turn of `turns()` and still reads the blank's volume
(`the_field_read_back_clips_its_volume_to_the_blank`).

**Why.** `lo` and `hi` stand in the frame the history was built in. A
carried history keeps them there and moves the frame: `History::turned`
composes the frame, and the `Body::blank_xy` field rides the carry through
`image_box`. A caller that reads `lo` and `hi` raw on a carried grid gets
a box in another frame; columns clipped to it lose material, and the
volume reads too small - the unsafe side. `None` means no clip: the
lattice over-reports, the safe side. Every near-identity rounding falls
to `None` as well, because the check is exact. The issue offers both
readings; the refusal is the smaller change, and the Prime Directive
prefers a visible refusal over a subtly wrong box.

**Dropped.** Applying the frame - mapping the box corners and taking min
and max, as `History::bounds` and `image_box` do. A side turn tilts the
box, so the XY footprint of a tilted box is not a box; the correct mapping
needs the 3D corners and a new reading of what the blank means for a
tilted grid. No output is wrong today: the only caller of `blank_xy` (the
box arm of `stock_sim_held.rs`) meets an identity frame. The machinery
would buy nothing now.

**Cost to change.** Small: the refusal is one `if` and one helper
(`Frame::is_identity`). Replacing it with the frame application touches
`blank_xy`, its doc, and the pinning test; callers keep working with
`None` until then.