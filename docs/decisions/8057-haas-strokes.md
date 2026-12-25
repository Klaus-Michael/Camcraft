## #8057 - Haas DT-1, Mini Mill and VF-2SS YT state their slide strokes

**Decided.** `haas-dt1.mch`, `haas-mini-mill.mch` and `haas-vf2ssyt.mch`
state `stroke` on X, Y and Z equal to their `-L..L` travel. Each description
names its Haas document:

| File | Stroke X / Y / Z | Document |
|---|---|---|
| `haas-dt1.mch` | 508 / 406 / 394 mm | Drill/Taps DT series flyer 39-20007B, page 2, DT-1, TRAVELS (prints 20.0 / 16.0 / 15.5 in and 508 / 406 / 394 mm) |
| `haas-mini-mill.mch` | 406 / 356 / 381 mm | Mini Mill Machine Layout Drawing (1/8/2024), page 4 (prints 16 / 14 / 15 in and 406 / 356 / 381 mm) |
| `haas-vf2ssyt.mch` | 762 / 508 / 508 mm | VF Series Small brochure V20181005 PL1, page 2 (VF-2SSYT: 30 x 20 x 20 in travels) |

The three files join `STATED` in
`crates/post/tests/post_engine/shipped_strokes.rs`. Their nine `stroke_*`
entries leave `OPEN_GAPS` in `machine_specs_cases.rs`, so the
published-specification check now holds them to the table. A new test in
`crates/app/tests/haas_machines.rs` pins that an X span one millimetre longer
than the slide is refused in one set-up, and a span of the slide's length is
not.

The nine rows of the three files in
`crates/app/tests/machine/shipped_checks_table.rs` move as a stated stroke
moves them, the same way as the `haas-vf2ss` rows: each probe now carries the
span note, and the `over` probe (stroke + 0.0001 mm about the centre) is
refused by the span check ("the program spans .. mm in X, the slide is .. mm
long") where it was refused by the position check before.

**Why.** The files stated no stroke, so the span check of #5767 did not judge
these machines: a program that spans more than a slide in one set-up passed
when each end was inside `-L..L`. The published table of #7285 (third slice,
PR #8059) already cites these documents for the travels, and the travels the
files state agree with them. The three PDFs were read again for this change
(2026-12-22); the values above are what they print.

**Dropped.** The rapid and feed rates of the Mini Mill (#8058): that issue
asks a question, and this change leaves the rates and their `OPEN_GAPS`
entries as they are. `haas-dm1.mch` and `haas-vf7-classic.mch`: no Haas
document that prints their travel was checked (the issue leaves them out).

**Cost to change.** One number per axis in each file; the two tests name the
expected values.
