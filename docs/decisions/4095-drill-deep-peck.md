## #4095 - Drill: optional "Deep-hole pecking" group (slice 1 of 2)

**Decided.** The Drill operation gets an optional group for the Deep cycle: a decrement per peck, a minimum
peck, chip breaking (a depth and a retract), an advance stop, a deepened start and a pre-positioning feed.
It is off by default. An old project, an old program and every golden stay as they were. This slice writes
no `CYCL DEF 205` or `G205`: that is slice 2.

Behaviour source: the published HEIDENHAIN user manual 533 190-22 (iTNC 530, cycle 205, pp. 346-348), read for
behaviour only. No vendor text and no vendor code is used.

**The chain is the program.** With the group on, the generator makes one explicit chain of moves. Verify, the
gouge check and the simulation read it, and every post writes the same moves as plain moves. The engine does
not give a hole of this kind to the post script as a cycle record. Laws (written in `deep_peck.rs`):
the first plunging depth counts from the deepened start; the peck shrinks by the decrement from the second peck
on and never below the minimum; chip breaks restart in each peck and stop when the break depth is not less than
that peck; the last peck is clipped to the bottom; after each peck but the last the tool goes to R, then
rapids down to the advance stop above the depth already cut.

**Chosen without asking (recommended option each time).**
- Chip-break field is a depth (as the manual's Q257), not a count: a count is ambiguous once the decrement
  shrinks the peck. Dropped: a count.
- Changing the cycle away from Deep while the group is on is refused by name. The values are never hidden or
  cleared without a word. Dropped: clear the group in the same command (it loses values silently on MCP).
- A dwell at the bottom is refused with the group (command and generator): a plain-move chain has no dwell
  word, so no post could write it. Slice 2 (native cycle) can carry the dwell. Dropped: silently drop it.
- The deepened start has no verify warning type. The generator adds a path note (shown on the status line,
  names the hole) when the stock ahead has no bore of the drill's size down to the start. Reason: a new
  persisted warning kind would touch every consumer of the warning list for one advisory.
  The rapid back into the hole needs no new verify rule: the existing law already clears a rapid that ends above
  the depth the earlier plunge cut at that XY, and convicts one that ends below it.
- File: version step 108, written only when a Drill operation turns the group on (or a plain cache holds a
  cycle that carries it). An older build refuses such a file as newer. v105 is taken by #7907, v106 by #8037
  and v107 by the UI branch of this issue. Whoever merges later renumbers.
- A chain has a size cap: 8192 moves for one hole and 100000 moves for the operation, counted while the moves
  are pushed. Each length of the group has a floor at the posted resolution (0.001 mm): a smaller length above
  zero is refused by name (zero = off). Dropped: a cap on the plunging depths only (tiny chip-break values
  multiplied them into millions of moves).
- A pre-positioning feed above the plunge feed is refused by name where the deepened start has no pilot hole
  (the feed would cut solid stock at a free feed). With a pilot hole the feed stays free. Dropped: the note
  alone.
- The time estimate counts the advance stop and each chip-break hop of a chain as feed: such a cycle is not a
  G83 whose re-approach is rapid.
- The group edits through the usual operation command, so it is undoable and works through MCP `edit_operation`
  (`deep_peck` object; `null` turns it off).

**Cost to change later.** The numbers sit in one struct (`cl::DeepPeck`) and one chain function. Slice 2 adds
the native cycle call on the Heidenhain posts from the same struct, with a move-by-move check of the written Q
values against this chain.
