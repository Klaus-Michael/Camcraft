## #8608 - Show missing setup name in Operation page Setup field

**What was decided:** In `crates/ui/src/egui_app/op_page/header.rs`, switched the Setup dropdown from `combo_owned` to `combo_with_missing`, using `setups.len()` as the index when the operation's setup name is not present in `setups` and passing `cur.as_deref()` as the missing label.

**Why:** Previously `position(..).unwrap_or(0)` displayed the first setup for an operation referencing a missing setup, and clicking that first setup sent no `SetOperationSetup` command because `s_idx == before`. In a single-setup document, users could not follow the post refusal message in the UI.

**Considered and dropped:**
- Adding a separate "move to Setup1" banner: `combo_with_missing` already solves this exact pattern across the UI (e.g. `tool_kind`) with minimal code.

**Cost to change:** Low; 4 lines changed in `op_page/header.rs`.
