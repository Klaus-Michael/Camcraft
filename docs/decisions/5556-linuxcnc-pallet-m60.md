## #5556 - Pallet change between setups in the LinuxCNC post (M60)

Date: 2026-12-16

**Decided:**
- Add `pallet_changer: bool` (`#[serde(default, skip_serializing_if = "std::ops::Not::not")]`) to `Machine` in `crates/post/src/machine/def.rs`. The one key is `general.pallet_changer` (true or false). A top-level `pallet_changer`, or a value that is not true or false, is refused by name. The mirror writes `general.pallet_changer` and the script reads `machine.palletChanger`.
- The LinuxCNC post declares `palletChange = true` and reads `PARAM Pallet`. The engine names the pallet in a warning when a script without that flag is given a stated pallet. A blank pallet is unstated.
- Write `M60` only when both sections name a pallet, the names differ, those names are the shuttle's two pallets, `machine.palletChanger` is true, `retractMode` is not `"none"`, and `liftZ()` wrote the retract. Otherwise `throw new Error(...)`, and write no `M60`. A third distinct name is refused. A program that names a pallet on only some sections is refused. The same name twice writes no `M60`. A program that names no pallet is unchanged. `0` counts as a name.
- A setup field that names the pallet stays on #5556. This change does not add one.
- `M30` shuttles the pallet once at the program end, and `M2` does not: the machine holds the last section's pallet under `M2`, and the other pallet under `M30`. The source is an rs274 interpreter run in the review of #6856 (`M30` calls `PALLET_SHUTTLE()`); no control was run. The LinuxCNC post now counts the shuttle and refuses, by name, a program that does not end on its first pallet (`docs/decisions/8617-linuxcnc-pallet-start-note.md`).

**Why:** LinuxCNC `M60` exchanges pallets and pauses the program. `M60` carries no pallet number, so a third name would bring the first pallet back and then cut the third pallet's work on it. A retract that `liftZ()` did not write would exchange at cut depth. A script that never reads `PARAM Pallet` would cut the next section on the loaded pallet.

**Considered and dropped:**
- Emitting `M60` without `machine.palletChanger`, without a written retract, or for any name change: unsafe, or wrong on a shuttle that holds two pallets.
- A setup field in this change. The stream word is in place. The field that emits it stays on #5556.

**Cost to change later:** The flag, the refusal, and `linuxcnc.cps`. The setup field is still #5556.

## Reference

- LinuxCNC G-code and M-code reference: `M60` (Pallet Shuttle and Program Stop — exchanges pallets and pauses the program until cycle start).
- Issue #8617 and the review of PR #6856: an rs274 interpreter run shows `M30` calling `PALLET_SHUTTLE()` and `M2` not doing so. No control was run.
