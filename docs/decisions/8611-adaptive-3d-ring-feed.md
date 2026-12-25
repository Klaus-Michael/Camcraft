## #8611 - The Offset rings of an Adaptive 3D level run without the thin-chip raise

**Decided.** A level of 3D Pocket or Multi-Axis Rough under Adaptive that is cut
as Offset rings (planner fallback, shell, rest, seam) runs at the op feed times
the thinning factor of its optimal load. It is the law and the note of the 2D
fallback (#7113), through one function (`machining2d::ring_feed::rings_feed`).

- **The whole level, not the rings only:** the ramp or helix into it, the link to
  the next ring, the side entry and the lead-out cut at the same width. The 2D
  pocket does the same. Dropped: a scale on the ring walks alone, which left the
  raised feed on those moves.
- **Feed optimization keeps a move's own feed as its top.** It wrote from the op
  feed after the ladder and put the raise back. Now it writes the lower of the two.
- **An operation that was generated before reads out of date.** Its saved path has
  the old feeds, so it must not post without a new Generate. Only Adaptive under
  50 % load, and 3D Pocket with feed optimization, take the new stamp. Dropped: a
  new stamp for every 3D operation.
- **The chip check stays as it is.** It judges the feeds that an operation states,
  not the moves, and allows the thin-chip raise for the pass feed. To judge each
  ring needs the engagement of each move: a change of its own.

**Cost to change later:** one function for 2D and 3D.
