## #5860 - the GUI deletes refuse a model that is still used

**What was decided.** The reference check of the MCP `delete_model` is now
part of the command layer: `DeleteEntity::unreferenced` (`crates/app/src/commands/delete_entity/refs.rs`).
The MCP tool and both GUI deletes (Delete Selected, delete by name) build
their command through it. A model that an operation (source, selection pick
or area pick) or a from-model stock still names is refused before any
history entry. The GUI says who uses it: delete by name puts the command's
whole sentence on the status line; Delete Selected puts
"`<name>` is used by `<user>`: not deleted - see Issues" on the status line
and the sentence with the way out in the "Delete" row of the Issues card
(the #6300 form).

**Why.** The two callers took different decisions for the same document.
The GUI left an operation with a source that no longer existed, with no
word to the user at the moment of the delete.

**Considered and dropped.**
- *A "delete anyway" mode in the GUI.* The issue permits one "if it is
  required". Nothing requires it: the user removes the operation or points
  it at other geometry, then deletes. `DeleteEntity::new` stays as the
  command without the check, for steps that delete and replace in one undo
  step (the text update in `crates/ui/src/state_text.rs`) and for tests.
- *The check inside `DeleteEntity::new`.* It would refuse those internal
  steps and each undo-exactness test that deletes a used body on purpose.
- *A check for models only.* The check is by name, as it was in MCP. The
  MCP tool reaches it only for a part model (`req_model` runs first). The
  GUI reaches it for each entity it deletes, so a placed profile that an
  operation uses is refused too. The sentence says "model" in both cases.
- *Delete Selected with a model and its operation both selected.* Each name
  is decided alone, in selection order. If the model comes first it stays
  and the operation goes; a second Delete removes the model.

**Cost to change later.** One function. A forced mode would be a second
constructor next to `unreferenced` and one more `CommandKind`.
