## #6898 - First slice of app-owned serializable `Request` enum and `Session::apply`/`replay`

**Decided:** Add `crates/app/src/request.rs` defining `pub enum Request` (`Serialize`, `Deserialize`, tagged `#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]`) plus `Session::apply(&mut self, &Request)` and `Session::replay(&mut self, &[Request])` in `crates/app/src/session.rs`.

This first slice covers 24 core document/setup/tool/entity domain commands (`Undo`, `Redo`, `SetUnits`, `SetStockBox`, `SetStockCylinder`, `SetStockFromModel`, `SetRawStockOnly`, `SetStockMaterial`, `SetWcs`, `SetWcsFlip`, `ClearMachine`, `LoadBuiltinMachine`, `SetToolNumber`, `DeleteTool`, `DuplicateTool`, `RenameTool`, `DeleteEntity`, `DuplicateModel`, `SetSetupWorkholdingRpm`, `SetSetupWcsFromPivot`, `SetSheetJob`, `SetPartInSpindle`, `SetTableStation`, `FaceToSize`). It validates through existing `camcraft_app::commands` constructors with zero new dependencies on `camcraft-geometry` or `camcraft-tools`. Every wire field (including `Option<T>` keys and nested `job`/`holding`/`station` structs) is strictly required and unknown fields are rejected so an omitted or misspelled key never clears a field. `Request::Undo` propagates `Session::try_undo` refusals as `Err`, `DeleteEntity::new` refuses setup entities (`DeleteSetup` handles setups), and `SetTableStation` refuses a `tool` / `station.tool` mismatch.

**The rule of the wire form:** a request does exactly what its text states, or it is refused by name; and an undo gives back the same saved document. From this rule:
- `SetStockFromModel` has no pose. The stock sits on its model, and a stated `pos` or `rot` is an unknown field. `SetStock` reads an identity location as "on the model", so a stated zero pose was not used before. Dropped: a nullable `pose`. No caller needs a stock away from its model, and the MCP tool refuses it too.
- A key that is given two times is refused at each level. The text is not read through `serde_json::Value`, because that map keeps the last value. For this, the three requests without a field are written `Undo {}`, `Redo {}` and `ClearMachine {}`: serde ignores extra fields on a unit variant.
- A number that is not finite is refused when the request is encoded. JSON writes it as `null`, and a `null` clears a limit.
- `Session::replay` stops with a `ReplayRefusal`: the place and the name of the request that refused, and the reason. The requests before it stay applied, and the text says that the document is incomplete. Dropped: a rollback. A crash recovery needs the part that ran.
- `DeleteEntity` keeps the `CopiedStock` mark (the same lines as on `main`) and the imported probe measurements of an operation, so its undo loses neither.

**Why:** Keeps the change additive and free of merge conflicts with `#7219` (open PR `#7358` on `script/mod.rs` and migrating UI `State` to hold `Session`) and the 120+ UI tests constructing `CommandKind::...`. It delivers the serializable wire form, `Session::apply`/`replay`, JSON round-trip, and a replay test producing an identical saved document.

**Remaining:**
- Migrating the remaining domain variants of `CommandKind` (`crates/ui/src/state.rs`) into `Request`.
- Routing UI dispatch (`crates/ui/src/state.rs`) through `Session::apply` once UI `State` owns `Session` (`#7219`).
- Routing MCP tool calls through `Request` / `Session::apply` (`crates/app/src/mcp/`). `delete_entity` then takes the "is used by" refusal that the MCP and UI deletes have (`delete_entity::user_of` on `main`).
