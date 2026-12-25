## #8617 - LinuxCNC post: the pallet start note and the counted M30 shuttle

Date: 2026-12-24

**Decided:**
- The post writes the note `(LOAD PALLET <name> AT CYCLE START)` once, at the first section that states a pallet, on a machine whose file states `general.pallet_changer` (the mirror key `palletChanger`). The note names the pallet that section runs on - the last `PARAM Pallet` stated before it - and `clean()` applies to the note only: a parenthesis would end the comment early and its other text becomes program words. `startPallet` keeps the full raw name for the end comparison and the refusal message. `onOpen` runs before any section, so the header cannot carry the note; a program that names no pallet, or that has no section, gets no note.
- At `onClose` the post counts the shuttles: the machine holds the last section's pallet, and the program end word shuttles it once more when the word is `M30` (`M2` does not shuttle). A program that does not end on its first pallet is refused by name (`throw new Error`, a hard refusal); the message names the pallet the machine holds and the first pallet. The check runs only for a program that stated a pallet on a pallet-changer machine and ran its sections.
- `M30` shuttles the pallet. The source is an rs274 interpreter run in the review of #6856 (`M30` calls `PALLET_SHUTTLE()`), recorded in issue #8617 and in `docs/decisions/5556-linuxcnc-pallet-m60.md`. No control was run. The end state is the last section's pallet under `M2`, and the other of the two shuttle names under `M30`. A program that names one pallet only cannot end on its first pallet under `M30` - the shuttle moves the pallet away from it - so `M30` refuses it too; `M2` ends it on that pallet.

**Why:** A pallet program whose end word shuttles the pallet away from its first pallet leaves the machine holding the wrong pallet for whatever runs next, with nothing in the program saying so. The note tells the operator what to load at cycle start; the counted end refuses the program that would leave the machine on another pallet. Both come from the issue's three programs: P1, P2 then `M30` ends on P1 (correct); P1, P2, P1 then `M30` ends on P2 (wrong); P1, P2 then `M2` ends on P2 (wrong).

**Considered and dropped:**
- The note alone, without the end check: the machine would hold the wrong pallet for the next run with no refusal. The issue asks for the count or the refusal, by name.
- The end check alone, without the note: the operator would not be told which pallet to load at cycle start.
- Checking only programs that wrote at least one `M60` (a single-name program passing): dropped. `M30` shuttles whether or not an `M60` moved the pallet, so a single-name program under `M30` ends away from its first pallet; passing it silently is the wrong answer the Prime Directive refuses. The uniform rule costs one option (`M2`) and is stated in the refusal.
- Counting the probe-stop `M2` writes (the `o<n> if` blocks of the probe guards): those are runtime conditional stops inside the program, not the program end; the post continues past them and `onClose` still writes the program end word. Out of scope for this check.
- A setup field that names the pallet: stays on #5556, unchanged by this decision.
- Writing the note at the first stated `PARAM Pallet` (head `6f9e4b15a4`): dropped after review 6498427898 on #8718, in two findings. (1) BLOCKER: the name went into the comment uncleaned, so a name with a `)` ended the comment early and its other text became program words; the note now carries `clean(startPallet)` and the pins name a parenthesized pallet. (2) SHOULD-FIX: with two `PARAM Pallet` stated before one section, the section runs on the LAST stated name while the note (and the end check, compared against the same wrong name) said the first; the note is now written in `onSection` at the first section that states a pallet, so it names the pallet the section runs on.
- Refusing a pallet name that is empty after `clean()`, or two names that match after `clean()`: deferred to #5556, when the setup field adds user input for pallets. For example, `A(` and `A)` both give `A`, and single non-ASCII characters give `?`. The motion and the end check use the full raw name and stay correct. The start note cleans the name only to keep the G-code comment valid.

**Cost to change later:** `assets/posts/linuxcnc.cps` (the note in `onSection`, the count and refusal in `onClose`) and the pins in `crates/post/tests/script_dialects/linuxcnc_pallet_start_note.rs`.

## Reference

- Issue #8617 and the review of PR #6856: the three programs, the `M30` shuttle from an rs274 interpreter run (`M30` calls `PALLET_SHUTTLE()`), and the expected note and refusal.
- LinuxCNC G-code and M-code reference (`linuxcnc.org/docs`): `M60` (Pallet Shuttle and Program Stop), `M30` (program end and rewind), `M2` (program end). No control was run for this change; the `M30` shuttle comes from the rs274 interpreter run in the review of #6856.
