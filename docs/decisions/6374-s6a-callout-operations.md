## #6374 - The operations on a replaced thread (slice S6a)

**Decided.**

1. **A thread mill is given the nominal size.** A Thread operation gets its major
   diameter from its hole: the hole radius plus the thread depth. On a tap-drill
   bore that is too large: 8.153 mm for M8x1.25 on 6.8 mm. Detect holes and the
   hole pick now give a Thread operation the basic minor radius (D1 / 2, ISO 724)
   for each hole that stands on a thread callout. The crests move in, never out.
   No gouge or collision check changes. Pin:
   `a_thread_mill_on_a_replaced_thread_takes_the_nominal_size`.
   **Not reached:** the solid law does not yet let that mill through, and the
   post is held ("cuts past the finish surface"). The wall of the bore is not
   the cause: the law accepts it. The causes are the faces that the bore opens
   through. The law has no proof for the exit face of a through hole (#7298; a
   plain 6.8 mm hole of the plate meets it too). And it looks for the rim of the
   bore at the declared radius (3.323 mm), while the bore is at 3.4 mm. The
   result is a refusal, never a path. Slice S6d and #7306 reach it: see
   `6374-s6d-true-bore.md`.
2. **The post is held when an operation cuts another thread.** For each tap and
   each thread mill on the axis of a callout, the major diameter (0.02 mm), the
   pitch (0.001 mm), the hand, the thread form and the number of starts must be
   those of the callout. M5x0.8 and No.10-32 are 0.006 mm apart in pitch, so the
   limit separates them. Pins: `a_tool_for_another_thread_is_held_by_name`,
   `a_thread_mill_that_reads_the_bore_as_the_minor_is_held_by_name`.
   The clause reads the path that posts, not the hole list. A stated bottom, a
   break-through and the run of a thread mill past the exit can take the tool into
   a thread below the stored floor. Each enabled copy of a pattern folder is read
   at its own place. A tap that is smaller than the bore goes through it on the way
   to its own hole, and that is no cut. Pins: `thread_callout_reach.rs`.
   A model that is the raw stock only is no part, so its callouts are not read
   for an operation on the stock or on picks.
3. **The thread depth is not judged.** A shorter thread than the model shows is
   the choice of the user.
4. **A hole with no thread operation does not hold the post.** The thread can be
   cut by hand or in another program. The readout of the next slice names it.

5. **A second pick on a replaced thread is the same hole.** The list holds the
   nominal radius and the model shows the bore. The pick is compared with both.

**Why.** The callout is the only record of the thread after the replacement. A
tap for another thread would pass every gouge check on a plain bore.

**Dropped.** A wider gouge limit on a callout hole, and a thread mill that reads
the callout at generation: the hole list would then show one size and the path
another.

**Cost to change.** One file and three one-line calls.

**Not changed.** A plain 6.8 mm hole that was never a modeled thread keeps its
reading: a thread mill cuts 8.153 mm there, as before.

## #6374 - the clause reads every finished part, and the axis error is read in the callout

**Decided.**
1. A cut is compared with the callouts of its own source and of every other
   finished part of the document. A path goes where its coordinates say: a pattern
   copy, or an operation with a hole that is far from its source, can stand in the
   replaced thread of a second plate. Fixtures and the raw stock only are no parts.
2. The axis error of a driven interval is read on the part of it that lies in
   the extent of the callout. A tap feeds from its R plane, so on a plate that is
   tilted by 0.05 degrees an R plane of 125 mm gave 0.109 mm of error and hid a
   wrong-hand tap that an R plane of 10 mm caught. Now both give 0.004 mm.
3. A pick on the wall that the model shows removes or toggles the hole that the
   same pick adds. Before, Remove did not find it.

**Why.** Each one is a way past the clause that the first version had.

**Dropped.** A wider axis limit. It would accept a tap that is really off the axis.

**Cost to change.** One function and one comparison.
