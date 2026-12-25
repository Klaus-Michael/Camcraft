## #7632 - The ribbon is one labelled row without tabs (flow slice 21)

**Decided.** The ribbon has no tab row. It is one row of buttons with their
names, 86 points high at each window size: Setup (Setup, Tools), the operation
families of the active setup's machine, and at the right Run (Generate,
Simulate, Post). The owner agreed to it on 2026-12-22 after an example of the
row for a mill, a wire EDM machine and a lathe. This replaces the tabs of
#5500 and the rule "labels from 800 points of window height" of #5889.

- The families follow the machine: a mill has 2D, Drill, 3D and Probe; a
  machine file with a rotary axis adds Multi-axis; a lathe has Turning and
  Drill; a sheet or EDM machine has its own family. The row never follows the
  selection inside a setup.
- A family shows its most used kinds and puts the others under "More", which
  lists only the kinds that have no button in the row. Each
  family gets its first kinds before one of them gets an extra one; then the
  row fills, so that no gap stays that a kind could fill. The user's pins
  stand first in their family.
- The name of a group opens the list of all its commands. With two or more
  setups the name of the Setup group is the active setup and its machine type,
  and its menu makes another setup active (flow v2, 4.2).
- A kind that lacks only its tool is not grey. Its hover says what it needs, in
  shop words: "Chamfer needs a chamfer mill or spot drill; add one in Tools",
  and a click opens the tool library. Grey is for what a click cannot solve: no
  stock, or a machine that cannot run the kind.
- Thread stands in the Drill family. Its catalog section stays Milling 2D.

**What left the ribbon, and where it is now.** New, Open, Import model, Save
and Save As: the File menu. The recent projects and models, and the example
projects: File > Open recent, Import recent and Open example. Undo, Redo and
Delete: the Edit menu. Panels, Theme and Fit: the View menu. Paths: the
Operations menu. Regenerate stale and all: the menu of Generate and of Run.
Deviate: the menu of Run. Stock and Origin: the menu of Setup. The build
badge: Settings > About, also from Help > About CamCraft.

**A machine without a rotary axis, and a document without a machine.** The row
then has no Multi-axis family. This refuses nothing: the Operations menu and
the command search still list each multi-axis kind, as before.

**Fold.** The Fold button stood in the tab row. View > Panels > Ribbon folds
the ribbon now. A folded ribbon shows the names of its groups, and each name
opens its menu; "Open ribbon" brings the buttons back. The saved preference
keeps its meaning.

**Dropped.** A folded ribbon with no height: a user whose saved preference is
"folded" would start without a ribbon and without a way back in sight. The
kit's own fit for this row: it gives up the last button of a group first,
which is "More". It still handles a window that is too narrow for one kind of
each family.

**Cost to change later.** The order of the families and of their kinds, and
the number that comes first, are one table (`crates/ui/src/ribbon_tabs.rs`).
The simulation row (flow v1 2.9) replaces the groups in
`panes/row_plan.rs::left_groups` and `run_group`.
