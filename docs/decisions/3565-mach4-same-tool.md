## #3565 - Mach4 post: an option that skips the tool change for the same tool

**What was decided.** `mach4.cps` declares the boolean option
`skipSameToolChange` ("Skip tool change for the same tool"). It is off by
default, and Off posts the same bytes as before.

With the option on, a section runs on when all of these are true:

- the same changer tool, already loaded by this program, with no stop, no
  optional stop and no trip home after it;
- the same setup, work offset, flip and origin;
- a stated spindle speed, the same rpm and the same direction.

A section that runs on writes its comment and its safe-start line. It writes
no `M5`, no safe retract, no tool comment, no `T M6`, no `G43` and no `S M3`.
It writes a coolant word only when the coolant code changes. Its first
traverse goes to the higher of two heights: the Z where the last section
ended, and its own clearance height. The move down comes after X Y.

A new speed or direction with the same tool gives the stop, the retract, the
tool comment, `G43` and the new `S M3`, with no second `T M6`. This is what
`tormach.cps` does (#6139).

A tilted section keeps the spindle on, but it still goes to the safe Z
before its traverse, because that traverse is X Y first in this post.

A tool that is loaded by hand and a touch probe never run on.

**Why.** On a router sheet with one cutter, the post wrote a spindle stop, a
trip to Z home and a tool change for each operation. The option is off by
default because a repeated `M6` can be wanted on a shop's own changer macro,
and because each posted program stays the same.

**Dropped.**

- The rule always on, as in the Tormach and grbl-family posts. It changes the
  programs of each Mach4 user.
- The same option in `centroid-mill.cps`. That post already keeps the tool.
- A traverse at the clearance height of the next section only, as Tormach. It
  can move the tool down at the end point of the last section.

**Cost to change.** One post file and its tests
(`crates/post/tests/script_dialects/mach4_same_tool.rs`).
