## #8342 - A malformed unit, arc tolerance, library units or setup machine key is refused by name

**Decided:**

1. **Machine length unit.** `mm_factor` returns a `Result`. No `units`, a null `units`, no `length`,
   a null `length` and `"mm"` read as mm; `"inch"` and `"inches"` read as inch (as before). Each other
   value (another word, another case, a number, a list) refuses the file:
   `machine file: kinematics.default.units.length must be mm or inch, not <value>`. A `units` that is
   not an object (for example `"units": "inch"`) also refuses: `kinematics.default.units must be an
   object, not <value>`. *Why:* the app's own machine validator (`units.length ... is not mm or inch`)
   already says the same for the length, and a `units` text is one more way to state inches that
   was read as mm. *Dropped:* case-folding `"Inch"` / `"IN"` to inch (the file grammar has two words;
   a guess is not a refusal).
2. **Where it refuses.** `parse_mch` and `parse_mch_tree` refuse. `parse_mch_tree` reads the unit
   before the part tree, so a file with no part tree also refuses. The URDF block reader keeps its
   list of refusals unchanged and reads a bad unit as mm: the file is already refused by the two
   readers, and the app's validator would otherwise show the unit fault twice. `trunnion_refusals`
   keeps its own unit read for the same reason.
3. **Arc tolerance.** The four aliases are read in the same order as before. The first one that is
   stated and not null decides: a number is read (scaled by the unit), each other value refuses
   `machine file: <alias> must be a length, not <value>`. A bad first alias is no longer skipped for a
   good later one. The range stays with `limits` (`rate_ok`).
4. **Tool and fixture library `units`.** Absent, null and `"mm"` read as mm; a text other than `"mm"`
   keeps its message (`units '<word>' are not supported`); each other JSON value refuses
   `<kind> library units <value> are not a unit word (lengths are mm)`.
5. **Setup machine record.** `SetupMachineDto` gets `#[serde(deny_unknown_fields)]`. The record has
   had only `path` and `machine` since it was added, so no file that a build wrote has another key.
   `machine` absent still opens (a setup that mounts no machine).

**Why:** Prime Directive, validate early: a malformed file is refused when it is read, not read as
mm or as "not stated".

**Cost to change:** a new length word needs one arm in `mm_factor` (and the app validator). An
older hand-edited file with one of these forms now refuses by name; the fix is to correct the file.
Any new key in the setup machine record now needs a project version step
(`deny_unknown_fields`: an older build refuses the newer file).
