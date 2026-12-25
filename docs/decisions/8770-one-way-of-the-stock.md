# One way of the stock through the setups (#8770)

**Decision.** `stock_sim::route` answers which setups the stock passes on its
way into a setup. The program simulation (`stock_sim_carry.rs`) and the rest
(`rest/across.rs`) both ask it. Each went from operation to operation before,
so a setup with no operation was in neither, and #8755 had corrected the rest
only.

Two such setups are read now:

- the setup that an old copy was made from: the stock starts on the real block;
- a setup with its own stock and no operation: a new block in a different hold,
  whatever its size, or a clip in the same hold to a block that the user set.

**Each step is from the setup directly before.** What a stock does at a setup (a
carry, a clip, a new block) depends on the pair of setups. The first form of this
change left out some setups and compared a pair that was not neighbours. A clip
was then read as a new block, and the probe expected 19.8 where 19.5 stood. So
the way is each setup, or the one step when it gives the same stock.

In the same hold, a block that `CreateSetup` copied and that nobody changed is no
word of the user. In a different hold, "Its own stock" is always his pick. In each
other case the way is the one step that it was: paths, stamps and verdicts of
such documents stay.

**The probe after a cut in the same hold.** With "Its own stock" in the same
hold the part was not moved, so the cuts before it are in the stock. The rest
reads that setup as uncut on purpose, which is the safe side for a path. It is
the wrong side for a probe that states the work offset. So the setup probe
reads what stands (`rest/standing.rs`): the simulation cuts the stock, and the
probe takes the exact face of the block, lowered to what the cuts left. One
function says which cuts count, for the height and for the stamp:

- A suppressed operation is not in the program, so its cut does not count. To
  suppress it makes the probe Stale.
- A setup on another machine starts on its own block, as the rest reads it
  (#404). To hold the probe there was the other way: it would block two machines
  that each have a block of their own.
- A cut that only a refused carry can bring there holds the probe.

After a turn the probe goes to the centre of what stands, as with a carried
stock. The digest of those cuts is
in its stamp, so such a probe reads Stale one time, and again when a cut before
it changes.

**A tilted cut before the probe.** The column grid does not hold a 3+2 cut. So the
probe of a setup in the same hold after such a cut is refused by name. It took
the face of the uncut block before, which can be a wrong height.

**Dropped.**
- To refuse the probe in such a setup: it is the default of a setup that holds
  the part in the same way, and the real height is known.
- To let the rest cross such a boundary too: it would take away material from
  the paths of all these documents. That is a question of its own.

**Cost to change later.** Small: one function with two callers.
