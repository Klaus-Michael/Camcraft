## #8880 - A pasted operation waits for a review when the part has another shape

**What was decided.**

1. The clipboard stores the shape of each body that the operation cuts
   (`geometry_signature`, or the sketch digest). At the paste, another shape,
   or a body that is not there, puts one review note on the copy. The post
   waits until the user marks the operation as reviewed.
2. The note is on each kind of operation, also on a kind that stores no
   place. The issue asks to hold the pasted operation, and a typed height is
   also a number from the old part.
3. An operation that cuts the stock is compared with the bodies in the stock
   (`bodies::can_cut`, #8605), not with the stock box. A turn of the part can
   fit a new box around the same part.
   - A place that goes from one part to another one (a stock made from another
     model) asks when the two shapes differ. #8605 asks nothing there, but it
     reads the pose only. Two equal parts ask nothing.
   - A copy that was made with no part asks when the paste finds one.
4. An open or a New clears the clipboard of the document that it replaces.
5. A document with a named entity is not a blank page. So a project that was
   opened from bytes stays open when the next project opens.

**Why.** The clipboard compared only the pose of the part. A project of
another part, or an update of the model, has the same pose, and the old holes
were posted beside the new part with no word.

**Dropped.**

- A refusal of the paste. The user can want the copy and correct it.
- To pick the holes again automatically. A guess can take another hole.
- A flag "opened from bytes". The content of the document is the fact, and a
  flag must be kept in step with it.

**Limits.** The part and the model are matched by name. A part that was
renamed between the copy and the paste gives one note too many. The user can
confirm it. A new part beside the first gives no note, and neither does a part
that comes under a DXF profile: those places belong to the drawing.

**Beside #8605.** Its note asks when a body lies at another place, or when
another body is cut. This note asks when the same body has another shape. A
copy can have the two notes, and one review clears them.

**Cost to change later.** Small. The rule is in one file
(`crates/app/src/commands/turn_places/shapes.rs`). The clipboard is not saved
in a project file.
