## #8275 - the tool editor's footer Apply writes every draft, and leaving asks first

**Decided.** The footer's Apply in the tool library editor queues, after the
form's steps and before a rename, the command of each draft that holds
unapplied edits: the holder (the same `SetToolHolder` as Apply holder, or the
same `SetToolProfile` as Apply profile when the drawn outline differs), the
body (the same `SetToolBody` / `SetLatheToolBody` as Apply body) or the
component stack (the same `SetStack` as Apply stack); only one of these three
(see below). The editor's whole Apply
runs inside one history group, so it is one undo step, as the footer's hint
already said. Cancel, the way back, the rail's list row and the window's close
button go through one question while `State::unapplied_drafts` names a draft:
it names each draft, "Keep editing" (and Escape) keeps them, and only the
confirm, which names the tool ("Discard <tool>"), drops them. A clean editor
leaves at once, as before. The rail refuses to open another tool while any
draft holds edits (it read the form only), and names the drafts.

**Why.** The report (#8275): a holder picked in the list was lost on the
footer's Apply and on the close, without a word, so the collision check read
the plain holder cylinder. The group buttons stay; the footer now lands what
the editor shows. One group keeps the hint "Apply is one undo step" true.

**Dropped.**
- Removing the group buttons (Apply holder, Apply body, Apply stack): a wider
  UI change (#6301's footer work); they still land one draft alone.
- An "Apply" answer in the question: a refused Apply would then have left the
  editor and lost the drafts. The question offers Keep editing or Discard; the
  footer's Apply stays one click away.
- Rolling the whole Apply back when a later step is refused: the editor already
  stops at the first refusal and keeps what landed (`run_library_tool_apply`);
  this keeps that rule, now inside the one undo step.

**Changes #4370's line** "Steps that already succeeded stay separately
undoable": the steps of ONE Apply click now fold into one undo step (one undo
takes back the form edit, the number, the holder and the rename of that click
together). An earlier Apply click is still its own step, so #4370's case (a
refused number, then a corrected Apply with the rename) still undoes the
rename alone.

**Two drafts that set the body: refused, not ordered.** The holder (pick or
drawn outline), an imported body and a component stack each write the tool's
ONE holder body (`SetToolBody::library` / `::spun` / `::new` replace it whole,
and a stack derives it). Landing two in one Apply means the later one replaces
the earlier one, and the earlier draft is then still "unapplied" (holder first:
the stack wipes the pick; holder last: the imported body or the stack's holder
body is lost and the tool no longer follows its stack). So while two of them
hold edits, the footer refuses by name and lands nothing
(`State::holder_body_drafts`, `footer_apply::clash_reason`); the user applies
the one to keep with its own button. One of them alone lands as before.
After that Apply the others are read again from the tool: the body and the
stack drafts were already; the holder pick now too (pre-review round 2 of
#8307). A pick survives a re-mirror of the holder draft only when the tool
then sits in that library holder (`State::holder_pick_landed`: its own Apply,
an alias such as "BT40 Weldon" kept as named); an imported body, a stack or an
undo that lands another body drops it, and a pick read before that body
landed is not unapplied (`ToolProfileUi::mirrors`). Else a later footer Apply
would land the old pick alone over the body just applied.

**A stack draft emptied of every link** lands as Detach (`SetStack` to none),
so after Apply the tool has the stack the draft shows and the leave question
is not asked about it. Detach writes no body, so an emptied stack is not one
of the drafts that clash: a holder or body draft beside it lands with it.

**A body draft that did not mirror the landed body** (an Apply since, an undo)
is not unapplied: the next draw mirrors it again. This keeps a lathe body
(placed in the turning frame on Apply, new facets) from asking after its Apply.

**Doors from outside the editor.** Properties' Edit in library
(`tool_summary::open_numbers`), a library holder's "used by" tools
(`holder_view`), a user holder's tools (`holder_form`) and the list's rows go
through `leave_prompt::open_tool`: another tool asks the same question (Discard
opens the other tool) over the Tools page, so Keep editing finds the editor,
and the tab and focus of the tool that stays open do not move; the same tool
keeps its drafts. The list's rows only
draw while no tool is open, so they never ask; they share the door for one
rule. The rail still refuses (the window's own rail, the drafts in view).
Internal re-opens keep `open_tool_in_library`: Duplicate's copy (Duplicate is
disabled while a draft holds) and a rename's new name (the footer's rename lands
last, after the drafts). A rename typed in Properties of the tool open in the
window still re-reads the editor under the new name, as before this change; it
follows a landed command, not a door, and is left as it was.

**Cost to change.** Small: the steps are built in `State::unapplied_draft_steps`
(`state_tool_drafts.rs`), the refusal in `tool_library_dialog/footer_apply.rs`,
and the question and the door in `tool_library_dialog/leave_prompt.rs`.
