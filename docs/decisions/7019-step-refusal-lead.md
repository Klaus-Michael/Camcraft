## #7019 - Lead a STEP solid refusal with its readings and the recovery advice

**Decided:** When an import reason contains the kernel's "<N> of <M> solid item(s) refused" and states the gap that refused the first item, the notice and the Issues-card row lead with one sentence: the count, the gap and the bound, in mm. The next line is constant advice: export a fresh STEP, because an STL keeps no exact surfaces. The whole reason stays in the notice, unchanged, under a "Kernel diagnostic" section that starts closed. Every other import failure, a STEP solid refused for a different cause included, looks exactly as it did before: the whole reason is in the open. The code is in `crates/ui/src/egui_app/import_failure/lead.rs`.

**Which numbers.** Only the first refused item's text is read.
- If that text has "validation failed: ", the gap and bound come from the one "(offset=<g>, tolerance=<t>)" pair after the last such marker. That line is the kernel check that refused the source. It counts only when it is one of the kernel's gap checks (Edge/Edge Gap, Edge/Vertex Gap, Bad Gap, Bad Vertex Gap): the other checks print the same pair for a different fault. The earlier "before healing" and "after healing" readings are not read.
- Otherwise they come from record.rs's "The source endpoint gap is <g> mm, above the <t> mm limit" or "a vertex sits <g> mm off its edges (limit <t> mm;".
- No pair, two different pairs, or a number that is not finite and positive gives no lead: the reason shows whole. The lead never shows a guessed number and never hides a cause.
- With several refused items, the lead says the numbers belong to the first item.

**Words.** The kernel line's bound is the edge tolerance of that check, so the lead says "tolerance". The record.rs bound is the file's vertex gap limit (VertexGapLimit), so the lead says "limit".

**Why:** The issue asks for a message change only. The importer's text already carries every number, and the UI is the one place that shows it.

**Dropped:**
- Structured refusal fields carried through KernelError, StepError and CommandError. That is a wider change across three crates for a message-only issue.
- A count-only lead for a refusal that states no gap (a surface model, a context with no length unit, a body placed twice). It hid the cause behind "Kernel diagnostic", and the reason already names it.
- Changing the kernel text. Other tests and tools match it word for word.

**Cost to change later:** If the kernel wording changes, the notice falls back to the plain reason. The unit tests in lead.rs and the end-to-end pin in `tests/view_notices/step_refusal.rs` show such drift. Moving to structured fields later would replace lead.rs without touching the notice layout.

**Seen, not changed:** The geometry layer adds " - re-export the model, or import an STL" to the end of the reason. The new advice line says what an STL loses. Changing that suffix is outside this issue.
