## #8271 - A Face says what the flat of its tool leaves above Cut Z

**Decided:** A Face whose tool cuts flat on less than its diameter reads its own rows with that flat (`Tool::face_width`) and states what stays above Cut Z as lost coverage. The Face then reads incomplete, not `ok`. Two places are read (`machining2d::face_flat_rest`):
- the band along each Y edge that the flat does not reach. This holds for one row and for many rows, and for a tool with no flat. The text gives the width, and for a corner radius the height of the ridge;
- the area beside a bridged hole. The rows stop a tool radius from the hole, so the flat stops short of it.

The stepover limit in the refusal of `face_to_size` is rounded down, with the function that the Face uses (`stated_reach`). The number in the text is always accepted.

**Why:** A 10 mm bull-nose with R5 on a 9 mm wide stock left a ridge 2.8 mm high at each edge and said nothing. The Prime Directive asks for a visible diagnostic. The note comes from the rows that the kernel lays, so a row that moves its flat to one free edge is read correctly.

**Changed from #8127:** The corner radius of a bull-nose beside a wall was not stated. It is stated now, because the material is there and the issue asks for it. A ridge of 0.001 mm or less is not stated.

**Dropped:** A refusal of one row with no flat. On a narrow rib the ridge can be some hundredths of a millimetre, and the user can accept it. The note gives the height, so the user can decide. A new field in `FaceParams` for the flat: 25 files build that struct, and only the note needs the value.

**Stale caches:** a saved Face reads Stale one time if the flat of its tool is narrower than its diameter. A Face with a square end mill keeps its stamp.

**Not changed:** the moves of each Face. The note about the area beside a bridged hole that no part of the tool reaches ("the rows leave ... unfaced") stays information, also for a square end mill. To make it lost coverage changes the status of a Face over most plates with holes, and each such cache must then read Stale.

**Change later:** `face_beside::with_flat_rest` is the one place for the text and the kind of the two notes.
