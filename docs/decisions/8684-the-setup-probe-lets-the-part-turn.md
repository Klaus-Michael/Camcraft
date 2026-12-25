## #8684 - The probe of "Probe work offset" does not stop a turn of the part

**Decided.** A turn or a move of the part skips the target of the probe that
"Probe work offset" made, while its mode is Face and its direction is down, as
the setup makes it. The operation is stale after the turn, and its next
generation puts the target on the new stock top.

**Why.** #8412 refuses a turn while a probe has a target that cannot follow.
This target is not a place that the user picked: each generation finds it
again (#6645). The refusal asked the user to set it, which has no effect.

**Dropped.**
- To carry the target with the part: the stock top after a turn is a different
  face, and the generation overwrites the target.
- To let each probe turn: the target of a probe that a user made is a place on
  the part, and it would touch at a wrong place with no message.

**Not covered.** A user who edited the mode or the direction of this probe gets
the refusal, as for a probe of their own.

**Cost to change later.** None for files: one condition in `turn_places`.
