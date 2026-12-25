## #8249 (part 1) - one "Keep the cut off the tool's tip" choice on Rotary Flow and Rotary Guided

**The reporter's words:** "at the end of the day the two options are doing
the same thing, just with different methods. the user would be trying to
avoid cutting with the tip of the tool so they shift off the center line.
Make it a drop down selection or checkbox in one line or something that
makes it clear what is happening."

**Decided.**

1. **One row, a drop-down.** Rotary Flow's Passes tab draws one row, "Keep
   the cut off the tool's tip", with Off / Tilt the tool / Shift the tool.
   The words stand as a caption over the drop-down: in the label column
   they were cut to "Keep the cut off the to..." at 1366 px.
   Below it: one line on what the chosen method does on the machine, then
   only that method's rows (Tilt: Tool lead angle, Side tilt angle, Max
   tilt; Shift: Lateral shift). The greyed rows and the "off while ..."
   reason lines of #7342 are gone. The row stands where the Lateral shift
   row stood (under the stated axis), so the Tilt rows moved up from below
   Link style. Module: `crates/ui/src/egui_app/off_tip.rs` (it replaces
   `rotary_flow_lean.rs`; that file's Link style row, moved there by
   #6762 part 1b, now sits in `rotary_guided_page.rs` beside the shared lead editor).
2. **Stored fields unchanged; the choice is read from them** (`off_tip::read`):
   a non-zero lead or side tilt is Tilt, a non-zero shift is Shift, both
   is "needs a fix", none is Off. Old projects open with the same values.
3. **The drop-down writes nothing except Off.** Picking the other method
   only opens its rows; the old method stays in the program, and a line
   says so ("... stays in the program until you set ..."). When the user
   sets a non-zero value of the new method, the old one is set to 0 in the
   draft (`off_tip::settle`). So a misclick round the drop-down changes no
   NC, and the page never stores both. Off sets both methods to 0 (that is
   its meaning); it is a visible change with its own line, and nothing is
   committed before Apply.
   - Chosen over "clear on switch": a switch that zeroes the old method
     would change the program on a misclick, which the issue rules out.
4. **Keep aside, not clear.** What Off or a new method's value takes out
   is kept in UI memory (egui temp data, never saved) for that operation
   while the page stays on it; picking the method again after Off brings
   it back, bit for bit. The memory is dropped when the page shows another
   operation, or when the values change from outside the page (an undo,
   an MCP edit), so it never restores into the wrong operation or over a
   newer value. A value taken out by the other method's value comes back
   only through Off: picking its method while the other method holds a
   value writes nothing (that would set both, or change the program from
   the drop-down); after Off, picking it brings it back like any value Off
   took out.
   - Dropped: storing the aside values in the project (a new field for a
     UI convenience; old files would differ).
5. **Max tilt belongs to Tilt.** In Rotary Flow `max_tilt_deg` reaches the
   kernel only through `AxisControl`, and the kernel reads it only to
   clamp a lead or side tilt (`tilt::command_axis` folds the leaned axis
   onto the cone; `command_axis_about` clamps the lead). Rotary Flow has no
   shank avoidance cone. The probe
   `tests::off_tip_page::off_tip_nc::max_tilt_changes_no_program_without_a_tilt`
   posts the same program for a max tilt of 5 and 90 with no tilt and with
   a shift, and a different one with a lead. So it shows under Tilt only.
6. **Both set** (an old project, MCP): the drop-down reads "Both set - fix",
   both methods' rows are open so either can be cleared,
   and generate keeps refusing it (`camcraft_app::operation::rotary_flow_lean`,
   unchanged). Picking Tilt or Shift there keeps that method and sets the
   other to 0 (aside): the program was refused, so no NC changes.
7. **Rotary Guided** draws the same row with Tilt the tool disabled; its
   hover and a line under the choice say why (no tool tilt on this kind
   yet; a stated lead or side tilt is refused at generate). A project that states one reads Tilt,
   with the reason line and the rows to clear it. There is no Max tilt row
   there (the field is not used by this kind's page). Its both-set line names the
   one method it can keep (Shift).
8. **The machine line for Tilt** follows `rotary_flow_lean::gate`: two
   rotaries hold the free lean; one table rotary turns the tool by the lead
   about it and refuses a side tilt; a spindle C refuses any tilt. The Shift
   line follows `rotary_flow_frame`: the tool axis stays parallel to the
   station radial, and the ball stands the shift beside the axis.
9. **Not changed:** generate, the refusal texts, MCP (it takes the raw
   fields, and no MCP text names the old rows), the setup sheet (it names
   none of these rows). Part 2 of #8249 (flat end mill and bull nose)
   follows after #8119 and #8246.

**Cost to change later:** UI only. The memory is one egui temp slot; the
law is four small functions in `off_tip.rs` with their own tests.
