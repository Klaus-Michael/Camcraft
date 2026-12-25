## #7899 - pins for the open findings of the side-on arc read (#7368)

**What was decided.** The open review findings of #7368 get failing tests, with no behaviour change: the hole of the ring chord, the level guard of the side-on arc read, and the split of `field_arc.rs`. The piece's level-flat section is now built by `LevelFlatArc::of(piece)` in `carry_side_section.rs`, reading `field_arc`'s `ArcPiece`; `ArcPiece::level_flat` is gone.

**Why.** Each of these parts could be removed with every `stock_carry` test staying green, and `field_arc.rs` was over its 400-line budget.

**Considered and dropped.**
- Editing the #7363 entry in `RECOMMENDED.md` (v0.33.0), whose "Cost to change later" line still names `ArcPiece::level_flat`: issue branches never edit `RECOMMENDED.md`, so this entry records the change instead. The #7363 entry is superseded on that one point: the section is read by `LevelFlatArc::of` from `field_arc`'s `ArcPiece`.

**Cost to change later.** Tests and one moved constructor; moving the section back into `field_arc` costs the file budget only.
