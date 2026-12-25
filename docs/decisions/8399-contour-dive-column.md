## #8399 - The dive of a lower level of an inside contour: pins only, no second fix

**Finding.** The fault of the issue (a plunge of 8.0 mm, and 12.0 mm with a pin
off the centre, for a stepdown of 4 mm) was on `main` `322142d5cf`. It is not
on `main` now. By reading, two later fixes cover the two places of the dive:

- #8444 (`contour_step::bore_plunge`): the entry Plunge dives in the room of a
  level only where that room is open down to the level above. Else it dives at
  the pass start, in steps.
- #8368 (`contour_pass_floor::opened_dive`): the dive in place of a ramp, helix
  or arc that does not fit goes down in an opened column, or is refused by name.

**Decided.** This issue adds tests only:

- the pin of the issue, a triangle, a pin off the centre and an item outside the
  pocket, with each entry and with several leads, level links and transitions;
- the Ramp case of the issue's comment, with the box at 170 places;
- the sweep of #8529 now judges the feeds of the entry Plunge too. It left them
  out because of this issue.

The first two also fail when an entry is refused by name, so a refusal cannot
hide a deep cut.

**Dropped.** The local fix of this issue (a dive over an earlier column, or in
steps): `main` reads the column in the two places above, and a second rule for
one dive can disagree with the first. Its cache salt is dropped too: no path
changes.

**Covered since the refresh of 2026-12-25.** The skip for the Arc lead with
the Arc transition (the descent of #8267) is dropped: #8267 and #8537 are
merged on `main`, and the case passes in the pins - all 12 combinations at
4.000 mm with 0 refusals (the pre-read probe of tank-agy,
https://github.com/NeoTech/Camcraft/pull/8938#issuecomment-8062251799, and
the own-test-file run of the refresh). Chosen: drop the skip and this line.
Dropped: keeping the skip while `main` reads the descent.
