## #8256 - The window offers the operations of the active setup's machine

The ribbon tabs, the Operations menu, the command search, the button gates
and the button tips read the machine of the first setup. With a mill in
Setup1 and a wire EDM machine in Setup2, no wire operation could be added
to Setup2 from the window.

**Decided.** One app function, `machine::active_work_kind`, gives
the work kind of the active setup (`part_in_spindle` exports it again, beside
`work_kind`). Each place in `crates/ui` that read
`work_kind(world, None)` now calls it.

**Why.** A declared setup of `None` means the first setup, as in an
operation that names no setup. A new operation joins the active setup, and
the create command already judges that setup. A function with its own name
says which of the two a caller reads.

**The Browser's operation menu** (`tree_menu.rs`) reads the setup of its
operation. Its case without an operation lists no kinds, so its kind has no
effect today. It calls the same function, as its comment states.

**Dropped.** A change of `None` in `work_kind` to the active setup: the
generator, the spindle law and the post read `None` as the first setup, so
that change could move a toolpath.

**Cost to change later.** Low: one function and its callers in `crates/ui`.
