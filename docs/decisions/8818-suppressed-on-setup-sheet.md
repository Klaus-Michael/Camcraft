## #8818 - The setup sheet leaves a suppressed operation out

**Decided.** The operation table of the setup sheet and the tool list walk
`active_program::active`, as the numbered steps, the cutting time and the
post do. A suppressed operation gets no row, and it adds no tool, travel,
time or tool change.

**Why.** The operator must load the tools that the program uses, and no
others. One walk for all the sections keeps them in agreement.

The readers of the same tool list follow it: the tool list export (CSV and
text), the readout and the total on the Setups page, and the tools and
totals of `cam.report()`.

**Considered and dropped.**
- *A row apart with the word "suppressed".* The issue permits it. It needs
  new wording and a second numbering beside that of the cutting time
  section, and it tells the operator nothing that the job needs.
- *A filter on the PRE-DRILLED ENTRY lines.* They can still name a
  suppressed drill operation as the maker of a hole. The toolpath still
  plunges down that hole, so a sheet that says "goes down no drilled hole"
  would be false. The lines stay as they are.
- *The tools table with the Edit buttons on the Setups page.* It has its own
  walk and still counts suppressed operations. It is not the exported sheet,
  so it is left for a follow-up issue.

**Cost to change later.** Low: the two walks and their two tests. A row
apart would read `active_program::membership`, which gives both lists.
