## #6981 - The suggested feed of an operation that follows slopes is held to Z

**Problem.** The machine check judges each axis by its share of a move's
feed (#7497), and the 3D ladder's vertical feeds run at the plunge feed
(#7526). The issue's job was still held with 2,714 problems: its 3D Finish
climbs the dome at the suggested 4000 mm/min and drives Z past the 1500 of
the shipped "Grbl 3-axis". The check was correct. The suggestion read the X
and Y ceiling only.

**Decided.**
- `cutting_limits::follows_slopes` names the kinds whose cutting moves can
  climb at any slope: 3D Finish, V-carve, Deburr, the edge-follow Trace, and
  the multi-axis and rotary kinds. Their suggested feed is held to the
  slowest stated feed of X, Y and Z (`hold_to_driven_axes`), with a note
  that says why. At that feed no move of any direction passes a limit, and
  the slowest-axis rule of a leaning path takes it too.
- The kinds that cut in level planes keep the X/Y ceiling. The check judges
  their entries, ramps and helixes, as before.
- The machine check, the generators and each posted word stay as they are.

**Why.** The report asked that the suggestion and the check agree. A
suggestion that the app's own post refuses is wrong. A check that lets Z run
past its limit is unsafe, so the check is not the side that moves.

**Dropped.**
- To read the slope from the generated path and suggest the largest feed
  that it allows. It is faster on a shallow relief. But the suggestion then
  depends on a current path, and the first suggestion comes before one.
- To slow only the steep moves in the generator. It gives the best cutting
  time, but it changes posted feeds and makes each path depend on the
  machine. That is a feature of its own.

**Cost.** On a machine whose Z is slower than X and Y, the suggestion of
these kinds is lower than before, also on a shallow surface where the old
one posted. The user can type a higher feed. The check then names each move
that is too fast for Z and the most that it may feed.

**To change later.** One function and its call in `cutting::suggest`. No
file format and no stored value.
