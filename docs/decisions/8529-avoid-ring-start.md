## #8529 - 2D Contour beside a "Do not touch" item: a whole ring that starts at a new place steps down there

**What was decided.** A lower level of a whole ring reads the cuts that the
path already posted, as a clipped piece does since #8397. Where its lead-in,
its walk or its lead-out runs over stock that is more than one stepdown high,
the entry, the lead-in and the lead-out are cut one stepdown at a time at the
new place. The walk is cut again only where it is not opened, or where its
two ends are apart. The asked entry stays, and a note names the level and the
place. The plane above is read as open only after such a pass.

The bore-side helix goes down beside the ring, in the core. The item can move
its orbit while the lead-in and the ring stay on their cuts. Thus the orbit is
proved apart: a level above landed on its plane with the same orbit, or the
orbit and its link to the lead-in are cut one stepdown at a time first. A helix
that keeps its place posts the moves that it posted before. Two reviewers of
PR #8538 found this case with a Linear lead (3 mm of stock under a rapid).

A contour with control or wear compensation gets no such pass: it is refused by
name in this case. The refusal is a guard. In 1369 item positions no
compensated ring got to it: each path was safe, or an earlier rule refused it.

**Why.** An item lower than the first level takes the room of the lead-in from
one level on. `column_opened` and `column_top` then read the new start as cut
by the level above. The rapid went 3 mm into stock, and the feed cut two
stepdowns deep.

**Dropped.** The same start for each level, fitted against the deepest level:
it moves the start of levels that are correct today, and it still needs this
proof where no common start exists. A refusal in each case: the part can be
cut safely.

A check of the lead-out of a level that stays down (level link Keep down): it
changed no path in 2166 item positions, thus it is not in the code.

**Not changed here.** A tabbed level. The bore-side Arc entry onto a lower
level, which cuts 0.175 mm over a 4 mm stepdown with no item also. The feed of
the Plunge entry with a moved dive point (#8399). The stand-in plunge of a
Ramp that finds no room (Perpendicular lead of 5 mm with an overlap of 3 mm): it
starts over the top of the stock and feeds 8 mm at a moved dive point, as #8399
says for the Plunge entry.

**Saved projects.** The scoped salt of #8397 in `stamp_salts.rs` gets a second
line for the same contours, because a path that was generated after #8397 and
before this fix can hold the bad rapid.

**Cost to change later.** Low. The rule is in `contour_avoid_start.rs`, and
only `emit_band_avoid` calls it.
