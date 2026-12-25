## #5489 - The machine type button is a preference, off by default (flow slice 43c, D32)

**Decided (owner, D32, 21 Dec).** Settings > Appearance has "Show machine
type on the ribbon", off by default, kept in the user's preferences
(`prefs.json`, key `showMachineType`), never in the document. On, the button
of today stands at the left of the ribbon, names the machine kind of the
active setup (which follows the selection since slice 43) and its list
changes that setup's machine through the same command and the same question
(`set_machine_mode`). Off, the ribbon starts with the tabs.

**Kept from today, a difference to D32.** The list takes the shipped
reference machine of the picked kind; taking the user's starred or default
machine of that kind first is not built yet.

**Dropped.** Removing the button code: v1 slice 21 must not delete it.

**Cost to change later.** Small: one check box and one guard.
