## #8304 - A playback shows the setup of the operation that plays

**Decided.** While a simulation is open in a job with more than one setup, the
3D view shows the part, the stock, the fixtures, the work zero and the paths
as the setup of the playing operation holds them. It follows the playhead at
the border between two setups, on a jump and on a step back. The playback card
names the setup. With the simulation closed, the view shows the active setup
again. The active setup, the undo list and the document do not change.

The active setup cursor stands on the playing setup for the time of one draw
and is put back before the draw returns. Commands are queued in a draw and run
after it, so no command runs with the wrong cursor.

**While the shown setup is not the active one, the view is for looking only.**
It takes no pick, shows no move and turn handles, and drops a drag that is
under way. A drag is read in the shown frame and lands in the active one: on a
part that is turned over it would go the other way. A click says why it picks
nothing. The camera works as before.

**The Deviate verdict** has its places in the frame of the setup that the
program ends in. Its sheet, its rings and its "Frame" buttons stand in the view
only while that setup plays. While another setup plays, the raw block is
drawn, and the card says that it is uncut.

**Why.** Many places of the view read the active setup. One cursor for the
time of the draw keeps them together; a setup argument through all of them
would leave the one that was forgotten in the wrong frame.

**Dropped.** To activate the playing setup with a command: it would fill the
undo list and change the page that the user has open. To turn a drag into the
active frame: the handles would then stand on a part that lies differently
from the one that moves.

**Origin.** The view rule and its tests are from the public commit
`dec7e58533` of qsmits. The look-only rule and the place of the verdict are
new here. The simulation card and the stock notes of that commit belong to a
UI that `main` does not have, and are not taken.

**Cost to change.** Low: `crates/ui/src/play_setup.rs` holds the rule.
