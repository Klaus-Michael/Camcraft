## #8495 - An outside contour names the gap between two parts that the tool cannot enter

**What was decided.** An Outside (or Auto) 2D Contour adds one note when two
picked parts are nearer to each other than the tool diameter plus the stock
to leave on each part. The note gives the place (the middle of the closest
pair of points), the width of the gap, the tool diameter and the stock to
leave. It names at most four gaps, the narrowest first, and counts the rest.
The path does not change. The two planners use one text (`part_gap_text` in
`camcraft-pathkernel`) and one measurement (`loop_gaps`, private to the
same crate: nothing else calls it, so it is not in the API of
`camcraft-geometry`).

**Why a note and not a refusal.** The lap round the pair is correct: it cuts
no part, and the outer walls are finished. Only the walls in the gap stay.
The issue permits a warning or a refusal. A refusal would stop a job whose
user wants only the outer walls, and it would stop jobs that run today.

**Why the closest pair of points.** The grown outlines join exactly when that
distance is less than two offsets. The first idea was to compare the number
of laps with the number of parts, but a part in the bore of a ring, or a gap
with an open end that is wide elsewhere, does not change that count in a
clear way. The pair counts only when the line between its points is in air:
the thin wall between a bore and the outline of its part is not a gap.

**Limits.**

- Finish bands: the note reads the stock to leave of the operation, not the
  allowance of the rough band. A gap that only the rough band cannot enter is
  cut by the last band, so nothing is said.
- A gap within 0.01 mm of the needed width is not named. The round joins of
  the offset are flattened within that value.
- One closest place for each pair of outlines. A long narrow gap has one
  place, not its two ends. A narrow notch in one outline is not a gap
  between two parts, and the note does not cover it.
- Outlines that touch (1 um) are one part.
- Inside contours do not get the note.
- V2 passes on only the note of the recipe itself. The notes of the entry
  stage stay out of the path, as before: that is a different change.

**Cost to change later.** Low. A refusal in place of the note is one branch
in `contour_recipe` and one in `say_part_gaps`.
