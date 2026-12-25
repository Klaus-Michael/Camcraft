## #8407 - a Zigzag or Auto stepover is held to what the tip of the tool clears

**Decided:** The rows of Zigzag and Auto in 3D Pocket, Rotary Offset and
Multi-Axis Rough take at most two times the stepover of the rings of Waterline
(#8136, #8445): the flat at the tip (`Tool::face_width`) or 0.6 tip diameters,
the larger one. A ball has no flat and takes 0.6 diameters. A wider one is
refused by name. Auto lays rows on each outline in these
kinds, so it has the limit of the rows. A square end mill keeps the diameter
for rows and half of it for rings.

**Why:** A point between two rows is at most half a stepover from the nearer
one. At one diameter a 6 mm bull-nose with a 1 mm corner left ridges of most of
a millimetre, and a ball ridges near its radius.

**Dropped:**
- A new field in `Pocket3DParams` for the tip: about 130 struct literals would
  change. The app checks the limit before it calls the planner.
- A warning in place of the refusal: Waterline refuses the same fault.

**Kept strict:** Where the flat is the larger limit, the rows may not be wider
than the flat, and no ridge stands. A 6 mm bull-nose with a 1 mm corner takes
4 mm. A step of up to 5.8 mm would leave a ridge under the 0.6 mm that a ball
may leave, and it is refused too. That is the standard of #8445 for the rings.
A wider limit for the rows only would give one tool two standards. The refusal
names the limit, and it is the safe side.

**Moved readings:** A saved Zigzag or Auto over the limit of a tool with a shaped
tip reads Stale one time (`stamp_8407`).

**Tests:** Eight Rotary Offset fixtures stepped a 6 mm ball by 4 mm, which is
over the limit of 3.6 mm. They step by 3.5 mm now.

**Not covered:** The 2D Pocket reads the diameter for its rings and its rows.

**Change later:** low. One function has the limits (`operation::waterline_reach`).
