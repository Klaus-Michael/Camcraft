## #7556 - A true isometric angle, and the turn-around button

**Decided:**

1. **One isometric angle everywhere.** `view_frame::ISO_YAW` (-45 degrees) and `ISO_PITCH`
   (atan(1/sqrt 2) = 35.26 degrees) replace the old -0.9 / 0.5 rad in `Camera::default`,
   `Camera::frame`, `ViewFrame::Mill.home()` and `actions::view_iso`. *Why:* Fit and a machine
   change land on the same angle as Isometric. If only `view_iso` moved, they would disagree.
   *Dropped:* changing only `view_iso`. Left as they were: the tool preview (`tool_model_view`,
   its own small view) and the seeded camera of the headless proof.
2. **Home stays the Fit command.** The issue says that Home keeps the direction of the view. It
   does not: Fit frames the document from the house angle (`Camera::frame`), so Home goes to the
   isometric view already, and to the true angle with this change. A test pins it.
3. **The turn-around button shows** (label "Turn around", the kit's own wording) and turns the
   view half a turn about the up axis, at the same height and distance. Two clicks are no change.
   In the Lathe frame the turn is about the frame's up axis, which is world X: the eye keeps
   its X, and its Y and Z change sign about the target (pinned by test, #8697). The kit's own
   words are "about its screen's vertical axis"; in both frames that is the camera's up.
   It is camera state, as every other view move: no command, no undo.

**Not in this change:** the eased view changes of #7556 and their setting. They change how each
view command feels and add rows to Settings, so they are a change of their own. The issue stays
open for them.

**Cost to change later:** the angle is two constants, the button one label.
