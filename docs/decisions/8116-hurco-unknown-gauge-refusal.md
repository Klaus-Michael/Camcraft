## #8116 - the Hurco export refuses a tool whose holder states no gauge length

**Decided:** a `.TCM` export refuses every row whose holder states no
gauge length (`RowGauge::Unknown`: a drawn profile, an imported mesh body,
a component stack), by name: `tool '<name>': its holder states no gauge
length (a drawn profile, an imported body or a component stack); use
.camtools`. A refused export writes no file. This supersedes the part of
the #8035 decision (`8035-hurco-unknown-gauge.md`) that wrote the file
with a warning for such a tool. `.camtools` stays the way out for these
tools and keeps the drawn holder whole. The warning machinery (the MCP
and script result's `warnings` field and the app status line's warning
list) is removed with it: once the rows are refused, a warning can never
come, and the MCP tool description changes in the same PR.

**Why:** the review finding of #8060 (the discussion comment on
`crates/tools/src/tool_table_hurco_export.rs`) says nobody has shown what
a WinMax control does with a tool that lacks `AbsoluteGaugeLength`: if the
control reads the missing element as length 0, a tool can run with a wrong
length at the machine, and the warning is the only guard. The Prime
Directive wants the output correct or visibly refused; a file a machine
may run at the wrong length on is refused, not warned. The order on #8116
(the issue's order comment) asks for a draft PR with pinning tests, and
the refusal is the stricter of the two options the finding names.

**Considered and dropped:**
- Keep the #8035 behaviour (write the file, warn per tool). That is the
  choice the #8035 decision file made and it dropped the refusal here
  ("that drops tools that the file can carry with no false number"). The
  finding names the warning as the only guard, and reserved the choice to
  the maintainer; the order on the issue asks for the code change.
- Refuse only the drawn or imported holders that stand above the shank,
  and keep writing a drawn body that ends inside the shank (its file
  carried no element on main either). The finding covers every tool that
  lacks the element, and a geometry-conditional rule would need the very
  control behaviour nobody has measured. The refusal is uniform.
- Keep the `warnings` field of the MCP and script result, always empty.
  A field that can hold no value is noise in the result shape; the
  description of the tool is updated with it.

**What stays:**
- `RowGauge::Stored` (no holder body, or a lathe body) writes the
  record's holder length, and `RowGauge::Known` (a library holder) writes
  the library gauge length, both as before.
- The holder diameter refusals are unchanged: a library holder the import
  cannot infer is still refused, and a component stack with a library
  holder body now meets the gauge refusal first.
- The reader keeps taking a file without the element as "no holder"
  (files from other sources, like the user's WinMax export that lacks the
  element on 2 of its 119 tools), pinned by the tools-crate test
  `an_import_of_a_file_without_the_element_gives_the_tool_no_holder`.
- The PathPilot export is unchanged: its table has no gauge column.

**Cost to change later:** small. The refusal is one `matches!` arm in
`build_tool_xml` (`crates/tools/src/tool_table_hurco_export.rs`). If the
maintainer confirms a control takes the missing element, removing the arm
and restoring the #8035 warning path (this file's superseded entry names
it) returns the old behaviour.