# docs/decisions - 8825

## #8825, #8826 - A Face under the stock bottom is refused; a face mill plans with its widest sweep

**What was decided.**

1. (#8825) A Face with its Cut Z more than 0.0001 mm below the stock bottom is
   refused by name when it generates. The text gives the two heights in the
   unit of the document. Cut Z at the stock bottom is legal.
2. The bottom is that of the stock that the operation meets: the stock of the
   setup, or the body that the earlier setups left. The height "Bottom of
   stock" gives the block before the first cut. Turned over, that is under the
   real bottom, so the refusal does not use it alone. If the body cannot be
   read (for example after a tilted cut in the earlier setup), the uncut block
   is used, and a note on the path says that the real bottom can be higher.
   A tilted Face reads the bottom along its own tool axis. Without a stock
   there is no verdict.
3. The refusal also applies when a plate or a vise is modelled under the stock.
4. (#8826) A Face plans with the widest diameter that the cutter sweeps, also
   when the tool is typed at the nominal size of its body. The descent, the
   run-on, the links and the edge bands read that value. The stepover limit
   still reads the flat at the tip.
5. (#8826) The live checks of the post judge a Face with that same tool: the
   fixture check with its pattern copies, the fixture clearance report, "Do not
   touch" and the first traverse. Without this, a jaw that is placed after the
   Face generated, 27 mm from the row of a 60 mm sweep, did not stop the post.
6. The caches of the affected operations read Stale one time (`stamp_8825`).

**Why.** A Face has no reason to go through the stock, and it is not known what
the stock stands on. The user has a good reason to type 50 mm for a cutter that
is sold as a 50 mm cutter, so a refusal of that tool is not a good answer. The
tool command already permits each value between the nominal and the widest
diameter (#8054).

**What was considered and dropped.**
- *A warning that holds the post (#8825)* - dropped: there is no legal case to
  confirm. A user with wrong stock corrects the stock.
- *Only a note, as for a through drill* - dropped: a drill must break through,
  and a Face does not.
- *Refuse each Face when the body cannot be read* - dropped: it also stops a
  legal Face after any 3+2 cut, and that Cut Z is wrong is not known.
- *Refuse a diameter below the widest sweep (#8826)* - dropped: it refuses the
  size on the box, and it changes tools that other operations use.
- *Change `Tool::diameter` for each operation* - dropped here: it moves the
  paths of other kinds. They are listed in #8826.

- *Use the widest sweep in the stock simulation and the rest-stock credit* -
  dropped here: those two model the cutter as a flat cylinder. At 60 mm it
  would take away material at the tip that the cutter leaves, and a later
  operation would then trust that. A part that moves into the path still stops
  the post, because the post reads the path again with the widest sweep.

**What it would cost to change later.** Small. The two rules are in
`crates/app/src/operation/face_job.rs`. A change of the result needs a new stamp
salt.
