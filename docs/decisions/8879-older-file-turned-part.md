# 8879 - an older file with a turned part asks its pattern folders

## #8879 - `checked()` scans the document's turned models, not only the setup

**What was decided.** `pattern::checked()` (the one rule behind the save
statement and the load question of #8412) is now true when the folder's
setup holds the part turned **or** any non-fixture model of the document
has a turned `transform_of.rot`. The scan follows the scope of the live
turn: a turn of any part asks each folder, once too many included (pinned
by `a_folder_with_a_member_of_another_part_remembers_the_turn`). A fixture
is excluded: its turn is workholding, and #8605 asks the operations on a
turned fixture by name (`left_behind`).

**Why.** The load question of an older file could only find a turn of the
setup alignment (`SetupDef::part_alignment`). A part turned by its own
model transform loaded with no note, and copy 2 of a non-hole operation
posted outside the turned part (the measured rows of #8879: `max_x=42`
and `max_x=82` on a silent `Ok` post). The `SrcRef::Stock` row decides
the scope: the stock names the stock entity, never the turned model, so a
member-source reading of `checked()` would miss it unless it resolved
stock to part. The document scan covers `Entity`, `Stock` and `Selection`
with one rule and no list of source kinds.

**What was considered and dropped.**

- A member-source scan (only the models the folder's operations cut):
  dropped, it misses the stock row and needs a stock-to-part resolution
  the review state does not have.
- Including fixtures in the scan: dropped, a fixture turn is not the
  part's turn (#8605 owns that question and asks by name); including it
  would ask twice on every fixture turn.
- The DXF profile gap: `MoveSketch` marks the folders when it turns a
  profile, but a sketch is not a model (`model::is_model`), so an older
  file with a turned profile and no statement still loads without the
  question. Out of this issue's "Done means" (cut models); filed as its
  own issue so this P1 stays a one-function change for its two counted
  reviews.

**What it would cost to change later.** Narrowing the scan to the members
of each folder would stop the over-ask (a folder of an un-turned part in
a document with a turned part asks once at the load). Over-asking is the
safe direction (the post waits, nothing posts wrong); narrowing it is a
behaviour change with its own test rows, never a silent edit of this one.

## #8927 - a fixture tag hides no turned part: the scan reads the live turn's exemption

**What was decided.** The `!model::is_fixture` exclusion in `checked()` is
replaced by the exemption of the live turn (`turned_exempt`): a body leaves
the turned-part scan only when it is a fixture **and** `bodies::is_workholding`
(a vise or a plate that CamCraft made) **and** no operation cuts it
(`bodies::cuts` over `bodies::stocks_of`, the read of the live turn's
per-op check at turn_places.rs:213; the folder exemption it mirrors is at
:197-201). A turned imported or tagged body asks at the load as the live
turn asks.

**Why.** The pre-check of the #8927 review (mkinney, comment 8060425260)
found the blocker candidate and tank-tbacon proved it (comment 8060767127):
a turned part that still holds a fixture tag (a Setup2 tag, a None tag, or
`UntagFixture` after the load) loaded with no DIRECTION note, and copy 2
posted beside the part (X -23 to 63). The `!is_fixture` exclusion of #8879
was wider than the live turn's: the live turn asks the operation that cuts
a workholding vise (the per-op read at turn_places.rs:213 marks it
`needs_review`), and only a vise no operation cuts stays exempt;
`is_workholding` says an imported vise can be a part too. One
rule must decide both cases: the scan reads the exemption of the live turn.

**What was considered and dropped.**

- The trial fix of tank-tbacon (two conditions, `is_fixture &&
  is_workholding`, no cut condition): dropped. Without it a workholding
  vise that an operation cuts and turns is exempt in the scan: the save
  states no turn (the pin row is red on its save-statement assert), while
  the live turn asks the operation that cuts the vise (turn_places.rs:213
  marks it `needs_review`). The saved record is silent where the live
  document is not. The three-condition version reads the cut the same way
  the live turn's per-op check reads it; the trial left the
  cut vise, the plate and the clamping rows unrun.
- Keeping `!is_fixture` and adding the tag routes as special cases:
  dropped, a list of tag routes is what #8879 replaced with one scan rule.
- The control row `a_moved_part_and_a_turned_fixture_ask_nothing` (an
  imported plug, tagged and turned): flipped to
  `an_older_file_with_a_turned_imported_fixture_asks`, because the live
  turn asks for such a body, and a new `a_moved_part_and_a_turned_vise_ask_nothing`
  pins the exemption with a CamCraft 6 in vise. The old row pinned the
  hole, not the law.

**What it would cost to change later.** Dropping the cut condition would
let a turned cut vise load with no question while the live turn still asks
the operations that cut it - the residual hole above. Restoring
`!is_fixture` reopens the proven blocker.
Both are behaviour changes with their own test rows, never a silent edit.

**Pin of the cut condition (added with the fix).** The cut condition has
its own row: `an_older_file_with_a_cut_turned_vise_asks`, the pair of
`a_moved_part_and_a_turned_vise_ask_nothing` (the same document, with one
contour cut of the vise added). Without the cut condition the exemption
hides the turned cut vise, the save states no turn, and the row is red on
the save-statement assert.
