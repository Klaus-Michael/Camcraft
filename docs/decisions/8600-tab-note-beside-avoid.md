# Tabs beside a "Do not touch" item: a true reason, and the arcs stay (#8600)

**Decision.** Two things of a tabbed 2D Contour beside a "Do not touch" item:

- A trimmed cut has no lead on a tabbed level (#8472). Where the first level of
  the ring has tabs already, no level above left stock there, so the two notes
  of the tab leads gave a false reason. Such a cut now says that the item trims
  it and that the tab fit did not measure a lead there. Where whole levels lie
  above the tabs, the two notes stay.
- When one fitted arc of a cut touched the item, all arcs of the cut became
  short lines, also at corners far from the item. Now each arc that is clear
  stays, and only an arc that touches runs through the points below it.

**Why.** The first is a wrong statement to the user. The second gives a long
program and a rough feed on a round corner, and no safety comes from it: each
arc that stays has the same check against the item as a whole fit has.

**Dropped.**
- To cut a lead on the trimmed cut when no level is above: the tab fit must
  then measure it, and a lead that nobody measured can cut full height (#8472).
- To fit the arcs again on each side of the item: a new fit can join points in
  a different way, and gives no more than to keep the arcs that are clear.

**Safety.** When an end of a fitted segment is no point of the cut, the cut runs
through its points, as before.

**Cost to change later.** Small: one note and one function.

**Saved paths (#8889).** A saved 2D Contour beside a "Do not touch" item keeps
its short lines and its old note until the user generates it again. It has no
stamp salt. The salts of #8397 and #8472 hold a path that can cut wrong; the
old path here is in tolerance and clear of the item, and only longer. A salt
would hold each such program at the post for no gain in safety. Dropped: a
salt for each cut with an item.
