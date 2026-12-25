## #8135 - A Slot Undercut refuses a stepover that leaves a strip between two passes

**Decided:** The limit is the width that the head cuts in one pass, at each height of the material (`undercut_reach`). A T-slot or keyseat cutter: its diameter. A dovetail: the narrowest width of its head in the material, at the top of the flank or at the flat inside its corner radius. A lollipop: the widest width of its ball in the material. The widest gap between two passes is the smaller of the stepover and the shift to the wall, so a slot that is too narrow for a strip still takes each stepover. A saved Slot Undercut that is refused now, or that has a new note, reads Stale one time.

**Why:** Past that width a strip stands from the floor to the roof. On a dovetail a wedge stands under the roof before the wide end of the head loses contact.

**Lollipop:** a ball has no flat, so each stepover leaves ridges and no limit makes the floor clean. Up to its diameter the operation generates, and a note names ridges higher than a tenth of the ball radius.

**Dropped:** The head diameter for each cutter: it leaves wedges beside a dovetail. A refusal of each lollipop with more than one pass: it refuses a usual groove. A lower ridge limit for the ball: the finish is the choice of the user, and no public number is a law. A new default stepover from the tool: the maintainer decides that.

**Change later:** `undercut_step_limit` is the one place for the limit. #8127 has the same refusal text for the Face; its `within_reach` can replace the text here after both merge.

## Rework of the #8135 review (BLOCKER + SHOULD-FIX)

**Decided (rework):** The disc head carries its corner radius (`Head::Disc { corner_r }`, read by `Undercut::of` from the tool). The step limit of a T-slot or keyseat is the flat at the floor: the diameter less two corner radii, held in `0..=r` with `max`/`min` so a garbage radius reads as none. `stamp_8135` reads the same `undercut_step_limit`, so the salt follows the fix. The `mod stamp_8135;` line joins the existing stamp-module line in `operation/mod.rs` (net 0 there, as #8140 did for stamp_8127).

**Why:** The review measured a D10 head with a 1 mm corner radius: it cuts 8 mm at the floor, and stepovers 9 and 10 used to generate with strips up to 2 mm standing there. The reviewer offered the flat as the limit or a refusal of a corner radius on these kinds; the flat keeps the cutter usable and names the true width in the refusal text.

**Dropped (rework):** Refusing any corner radius on T-slot and keyseat cutters: it refuses a usual tool and changes the tool sanity law, for no gain the flat does not give. A changed `rho` or solid model for the rounded rim: the reviewer asked for the limit, and the solid model is the verifier's and the stock simulation's reading; it stays as it is. A new refusal of a negative or over-head corner radius: `refusal` does not name them, and the limit clamps them instead (a negative radius reads as none, an over-head radius holds the limit at zero and the refusal names "no flat").

**Findings (NIT of review 6465015035, not fixed in the rework):** (1) `slot_undercut_op.rs` reads the material depth from a typed Top Z field without a name of its own; a later change can give it one. (2) `ridge_note` names ball ridges over the floor only; a lollipop under a roof can leave ridges the note does not name. Both are recorded here as facts about the current code, one time, without a claim on them.
