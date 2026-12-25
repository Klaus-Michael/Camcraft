# Custom Ops: build an operation from path-kernel stage blocks

Research note for issue #7691. It answers the six research questions and
lists the sub-issues. It holds no code. The sub-issues are not filed until
a reviewer checks this note.

Sources: the body of #7691; the maintainer comment on #7691 (2026-12-18:
the wire EDM use case, question 5 and question 6);
`docs/design/path-kernel-k0-rev3.md` (the "k0 note"); #7534 (the operation
graph pane, read-only); #7536 (real stage values in the pane); #4895 (the
path-kernel stack). Code anchors are read at `main` `ebd7ebc80`, unless a
line names an open PR branch.

## 1. Question 1: which stages can stand alone as a block, and what are their typed ports?

The kernel runs one chain of stages (k0 note, section 2.1):

```text
recipe -> region -> seed -> boundary -> distance -> guide -> order
       -> load -> link -> entry/exit -> finish -> fit -> converter
```

The `converter` step (camcraft-motion) turns the kernel plan into one
toolpath. It is not a block a user wires.

What `main` holds today:

- The `Stage` enum is `crates/pathkernel/src/verdict.rs:11-19`. It has
  eight values: `Recipe, Region, Guide, Order, Load, Link, Entry, Exit`.
- Every stage returns a `Verdict<T>` (`Done`, `Incomplete{gaps}`,
  `Refused`), with `postable()` at `verdict.rs:270`.
- The typed stage signatures are one trait each:
  - `GuidePlanner::guide(&KernelRegion, &GuideChoice, tol) ->
    Verdict<GuideSet>` (`crates/pathkernel/src/guide.rs:287-290`)
  - `OrderPlanner::order(GuideSet, &KernelRegion, &OrderChoice,
    Option<&Region>) -> Verdict<OrderedSet>` (`order.rs:132-136`)
  - `LoadPlanner::control(OrderedSet, &KernelRegion, &dyn StockRead,
    &LoadControl, tool_r) -> Verdict<Controlled>` (`load.rs:256-260`)
  - `EntryPlanner::entry(&Cut, &KernelRegion, &Region, &EntryChoice) ->
    Verdict<Entry>`, and `exit` (`entry/mod.rs:229-232`)
- The port types are the choice types: `GuideChoice::{Rings, Rows, Medial,
  Trace, Helix}` (`guide/choice.rs:204-213`); `LoadControl` with
  `Trochoid{width,pitch}` and `ConstantEngagement` (`load.rs:60-96`);
  `Recipe` is one choice for each stage (`recipe.rs:17-48`), and
  `Recipe::new` checks the cross-stage pairs (for example
  `RINGS_REACH_NEEDS_RINGS`).
- The five new stages of the k0 note (`Boundary`, `Distance`, `Hairpin`,
  `Finish`, `Fit`) are not on `main` yet. They land with the open
  path-kernel PR stack (for example #7609, #7626, #7639, #7643, #7582,
  #7591, #7681). Their port tables are the k0 note, section 4: each
  stage has one specification table with fixed rows: name, `Stage` value,
  position, inputs, outputs, invariants, refusals, law test (decision
  `4895-stage-spec-form.md`).

There is no stage registry on `main`. The enumerable list today is the
operation-kind registry (`crates/app/src/operation/kinds.rs:1-14`,
`OpType` at `types/sel.rs:134-179`). The first block catalogue exists only
on the #7534 branch (PR #7568, tip `a89119a78`): `POCKET_NODES` in
`crates/app/src/operation/stage_trace.rs` lists eight nodes
(`Boundaries, Heights, Guides, Order, Load control, Cuts, Links, Entry
and exit`) with `POCKET_WIRES`, behind the `StageProvider` trait. It is
2D Pocket only.

The stages that can stand alone as a block, with their ports from the k0
tables (section 2.2 and section 4):

| Block | Input ports | Output ports |
|---|---|---|
| region | the clearing region, the walls, the islands | the kernel region |
| seed | the entry point S (auto or a user pick) | S for the fields |
| boundary | the region; S; the cap (optional); the corner round radius; the ray count; the tolerance | the boundary field R(phi); the convex corner places; the uncovered area |
| distance | the region; S; the step; the first front; the tolerance | the distance field g; the fronts; the branches; the cut locus |
| guide | the strategy choice and its inputs (spiral: S, r0, step, R(phi), cap; fronts: S, step, the opening spiral, g; rings: the walls, the step, the ring reference; rows: the angle, the step, the closing ring) | the guide curves |
| order | the guide curves; the direction; the start points | the ordered curves; the branch order |
| load | the ordered moves; the step; the stock read; the tool radius | the load reading; the exempt places |
| hairpin | the ordered fronts and branches; g; the region; the step; the turn-back list; the direction | the strokes with one hairpin each; the feed class of each move |
| link | the strokes; the lift choice | the linked moves, stay down or lift with a reason |
| entry/exit | S; the helix diameter and angle; Z_top; the clearance; Z_f | the helix and the flat circle; the lead-out; the `IntoMaterial` proof |
| finish | the walls of the level; the cleared region; the tool; the direction; the lead kinds | one closed wall lap for each wall; the plunge points |
| fit | the plan with exact curves; the fit tolerance | the plan with G2/G3 arcs and G1 lines within 0.005 mm |

Three rules for the catalogue:

1. A graph must end in `fit`. The fit stage is the last kernel stage
   before the converter (k0 note, section 4.6). A graph with no fit block
   is refused at creation time, by name.
2. A block exposes its ports as typed values. The wire check compares the
   output port type of one block with the input port type of the next.
   The types come from the stage traits and choice types above, not from
   a guess.
3. The catalogue is generated from the kernel. When a stage PR adds a
   `Stage` value, the catalogue row comes with it. A stage with no
   catalogue row fails the catalogue test (sub-issue 1).

Multiple outputs (the wire EDM use case): the plan already holds more than
one curve. The fronts strategy splits a front into branches A and B (k0
note, section 4.2). The finish stage makes one lap for each wall loop
(section 4.5). One plan holds several path groups. A custom graph can
expose each `fit` output as one path group, and the links between the
groups are ordinary link moves. Question 5 gives the post rule for these
groups.

## 2. Question 2: how is a graph stored in the project file, and how does it migrate?

The project file is the public persistence contract
(`crates/app/src/project/mod.rs:1-83`): plain DTO structs, entity order by
name, save-load-save is byte-identical. The facts:

- The file carries a version: `ProjectFile { version: u32, .. }`
  (`crates/app/src/project/file.rs:464-466`).
- The unconditional step is `PROJECT_VERSION` (`file.rs:252`, value 88 at
  `ebd7ebc80`). Conditional sub-format steps sit above it (v86 to v97 are
  seen in `file.rs`). The version stamp is picked at save
  (`part_in_spindle_wire.rs:18-89`).
- A build that cannot read the file refuses it:
  `ProjectError::UnsupportedVersion` (`apply.rs:608-611`), with the
  message "unsupported project version {0} (this build writes
  {PROJECT_VERSION})" (`file.rs:449-450`).
- Migrations run at load, one version step at a time
  (`apply.rs:3-15`, `check_and_apply`, each step guarded `if from < N`;
  examples `wcs_migrate` at `apply.rs:499`, `fidelity_migrate`,
  `pocket_adaptive_migrate`, `units_migrate` at `apply.rs:595-606`). The
  contract: "v1-v22 files migrate on load, one version step at a time"
  (`mod.rs:83`).
- An operation kind joins three exhaustive dispatches: `OpParams` (one
  variant per kind, `types/params.rs:23-30`), `ParamsDto::from_params` and
  `to_params` (`project/params_impl.rs:13-18` and `:1572`), and the
  operation row DTO `OperationDto` (`project/entity.rs:443`; the live
  component `Operation` at `schema.rs:655-676`). The roundtrip test
  `crates/app/tests/project_roundtrip.rs` covers the file.

The design for a custom op:

- A custom op is one operation kind. It joins the three dispatches above.
- Its parameters hold the graph: a versioned payload with the nodes (the
  stage name and the parameter values of each block) and the wires (each
  connection: output port to input port).
- The payload carries its own format version, next to the file version
  gate.
- A build that cannot read the payload (an unknown stage name, an unknown
  format version) refuses to open the file, with a diagnostic that names
  the kind and the version. It never guesses and never drops the op. This
  is the `UnsupportedVersion` pattern applied to the payload.
- Migration is forward only and follows the one ladder the project file
  already uses: a new step in `apply.rs`, guarded by the payload version,
  then the stamp.

## 3. Question 3: what does the right-click entry look like, and which settings gate it?

The body of #7691 fixes the shape:

- The entry is named "Custom Ops".
- It is not in the Create menu and not in the ribbon.
- It is only in the right-click menu of operations, at the bottom, hidden.
- The setting `DEBUG Operation graph` (default OFF) keeps the feature
  hidden. With the setting OFF, no entry shows and no custom op can be
  made or generated.

The anchors:

- The operation right-click menu rows are listed in
  `crates/ui/src/egui_app/tree_menu.rs:89` (`lines`, with "Paste
  operation" at `:120`) and activated at `:162` (`act`); the drawing side
  is `browser_menu.rs`; the test is
  `crates/ui/src/egui_app/tests/operation_context_menu.rs`. A hidden entry
  joins the row list, drawn only while the setting is on.
- The setting pattern on `main` is `DEBUGGING V2 PATHS` (#7382): a field
  in `ViewPrefs` (`crates/app/src/prefs.rs:102-104`), copied to `State`
  (`crates/ui/src/state_prefs.rs:48`), a row on the settings page
  (`crates/ui/src/egui_app/settings_planner.rs:17-40`). `DEBUG Operation
  graph` follows the same chain.
- The pane and the flag already exist on the #7534 branch (PR #7568, tip
  `a89119a78`): `operation_graph.rs` (an egui-snarl node editor, built
  only while the setting is on), `state.rs:2202` (`debug_op_graph`,
  default false), `settings_planner.rs:49-51` (`DEBUG_OP_GRAPH = "DEBUG
  Operation graph"`), the View > Panels row at `layout/mod.rs:108`, and
  `stage_trace.rs` (the `StageProvider` trait and `POCKET_NODES`).

The pane dependencies: #7534 shows one operation as a stage graph,
read-only (PR #7568, in review). #7536 wires the pane to the real stages
of the path kernel (open). Custom Ops edits the graph in that pane. Both
issues come before the editor sub-issue.

## 4. Question 4: which checks run before Generate?

Three gates, in order. Each gives a named refusal. None is optional.

1. **At creation (the graph check).** The body of #7691 names the cases:
   a missing input, a wire of the wrong type, a loop, or a stage the
   kernel refuses. Each case gives one named refusal. A graph with no fit
   block is refused (section 1, rule 1). The check runs when the graph is
   made and again on every edit.
2. **At Generate.** The graph runs as a recipe: the stages run in the
   chain order, each stage law runs, and the load limit runs (k0 note,
   sections 2.1 and 5). The refusal table of the k0 note (section 8.1)
   applies to a custom graph the same as to a built-in op: `LOAD_OVER`,
   `FIT_NOT_REACHED`, `SEED_OUTSIDE` and the rest. The code pattern:
   - Generate refuses by name with `GenError::Invalid` before it runs
     (`crates/app/src/operation/generate.rs:12-18` logs the refusal; the
     `GenError` enum is `crates/motion/src/machining2d/gen_error.rs:30-55`:
     `Invalid, At, Ghosted, Empty, Model, Cancelled, Geo`; examples at
     `generate.rs:163-172`).
   - Named refusal constants follow the pattern of
     `crates/app/src/operation/rest_op.rs:33-49`.
   - The new planner is gated per kind: `PHASE1_KINDS` (16 kinds) and
     `check_engine` in `crates/app/src/operation/planner_switch.rs:14-67`;
     the engine switch is `CAMCRAFT_PLANNER`
     (`crates/pathkernel/src/engine.rs:10-21`). A custom op joins this
     gate: it plans on the new engine only when the graph runs.
3. **Before the post.** A `Refused` or an `Incomplete` verdict blocks the
   post (`verdict.rs:222-270`; k0 note, section 8.3). The gouge,
   collision and stock checks run on the custom path the same as on a
   built-in path: `verify_bodies_with_prior` at `generate.rs:4863-4868`
   into `crates/sim/src/verify/engine.rs:28-47`; the avoid check
   `verify_avoid` (`crates/app/src/operation/avoid.rs:236`) and the live
   re-check at post (`avoid.rs:330`). The post gate is the `GateReport`
   (`crates/app/src/posting.rs:544-551`, fed at `:940-1000`). A custom op
   gets no exemption (#7691 body).

## 5. Question 5: which machine and post kinds can take a multi-path output?

The maintainer use case (comment on #7691, 2026-12-18): wire EDM
prototyping. Two paths (the upper and the lower contour) cut different
shapes, and the wire runs between them. One custom op can hold more than
one output path.

What the code holds today:

- One operation produces one toolpath: `Toolpath { moves: Vec<Move>,
  cycles: Vec<Cycle> }` (`crates/cl/src/cl/path.rs:26-30`), one ordered
  move sequence. No operation kind emits several distinct toolpaths.
- The multi-output precedents are different: pattern folders post shifted
  copies of one cached path (`schema.rs:730-760`,
  `posting.rs:1174-1176` and `:1274`), and one NC file is written per
  machine mount (`crates/app/src/posting_mounts.rs:242`).
- The post dispatch is per machine kind: `post_serves(name, kind)` and
  `default_post_for(kind)` (`posting.rs:100`, `:135`), the native AGIE
  branch and the script body inside `post_script_as`
  (`posting.rs:563-620`). The gate report blocks a bad post
  (`posting.rs:544-551`).

The design:

- A multi-output graph is one plan: the path groups are ordered move
  subsequences of one `Toolpath`, and the transfer between two groups is
  an ordinary link move (lift with a reason). The `Toolpath` shape already
  holds it; no new output type is needed.
- The post writes one NC program per machine mount, in tree order
  (`posting.rs:553-561`). A multi-group program is one ordered sequence,
  so any post that can write the moves can write it.
- The real limit is the machine and post kind. A machine kind with no
  wire post, or a post that cannot write the wire moves of its machine,
  refuses the custom op at the post step, with a named diagnostic that
  names the op, the post and the group count. The refusal joins the
  `GateReport`.
- A prototype that no post can write stays a simulation only. The app marks
  it, and the post refuses. It never writes wrong G-code (Prime Directive).
- The first prototype kind, wire EDM, needs a post kind that writes the
  wire moves. The k0 note lists "Wire Contour" as a phase-5 kind that
  needs a guide pair (#4915 to #4917). The custom-op post rule and the
  Wire Contour guide pair are separate work; the custom op does not wait
  for it, and the Wire Contour kind does not wait for the custom op.

## 6. Question 6: does a prototype use the same stock and collision check?

Yes, with one rule for the wire.

- The existing checks consume the path and the bodies:
  `verify_bodies_with_prior(&path, &ctx, &material.bodies, .., Z_TOL)`
  (`generate.rs:4863-4868`, entry points
  `crates/sim/src/verify/engine.rs:28-47`); the load stage reads the stock
  through `&dyn StockRead` (`load.rs:256-260`). The machine limits are
  checked at post (`crates/post/src/machine/check.rs:52-110`).
- Wire EDM has no tool body in the mill sense. The rule: the wire is
  modelled as a tool body. It is a straight segment of the kerf width
  that spans the full depth between the two guide surfaces. The kerf is
  its diameter. With this body, the same sweep, gouge and collision
  machinery checks the wire path, and no check is skipped.
- The rejected alternative: run the wire checks with no body. It is
  rejected. A silent wrong answer is the worst failure (Prime Directive),
  and an unchecked wire path can cut air where the die should be.
- The rule needs the verify entry to take the wire body for the wire
  moves. It is one input of the existing sweep, not a new check lane.

## What does not exist yet (the research reading)

- No stage registry or block catalogue on `main`. The only enumerated node
  list is `POCKET_NODES` on the #7534 branch, 2D Pocket only.
- `pathkernel::Recipe` has no caller outside the crate on `main`. The
  recipe wiring and the new stages land with the open path-kernel PR
  stack. The per-kind construction that Custom Ops rides is part of that
  stack, gated by `planner_switch.rs`.
- No operation kind emits more than one toolpath (section 5).
- The morphing spiral stage has no code on `main`; it is a k0 design
  (section 2.2) and its stage PRs are open.
- The air-only PR (#7478) says enabled files require reader version 103.
  The version ladder on `main` at `ebd7ebc80` is `PROJECT_VERSION` 88 plus
  conditional steps (v97 seen). This note relies on the version mechanism
  (ladder, `UnsupportedVersion`, stepped migration), not on one number.

## Sub-issues (listed, not filed until this note is reviewed)

Each sub-issue names its own "Done means:" line. The order shows the
dependencies. The maintainer decides the priority; `P5` is a first guess
(#7691 body).

1. **Catalogue: the kernel publishes its stages.** One issue adds the
   catalogue: every `Stage` value with its input ports, output ports and
   parameter ports, from the stage traits and the k0 specification tables.
   It generalises `POCKET_NODES` of the #7534 branch.
   Done means: the catalogue lists every `Stage` value with typed ports;
   one test pins the list; a stage with no catalogue row fails that test.
2. **Graph model and the creation check.** One issue adds the graph type
   (nodes, wires, versions) and the creation check of section 4.1.
   Done means: a graph with a missing input, a wire of the wrong type, a
   loop, an unknown stage or no fit block is refused by name at creation;
   one pinning test names each case.
3. **Project file: store and read a custom op.** One issue adds the kind,
   the versioned payload, the refusal of an unknown version and the
   migration step (section 2).
   Done means: a project file stores a custom op and opens it again; a
   build that cannot read the payload refuses to open the file with a
   diagnostic that names the kind and the version; one test pins the gate.
4. **The hidden entry and the graph editor.** One issue adds the
   right-click entry, the `DEBUG Operation graph` gate and the editor in
   the operation graph pane (section 3). It stacks on #7534 and #7536.
   Done means: with the setting OFF, no entry shows and no custom op can
   be made; with the setting ON, the right-click menu shows Custom Ops at
   the bottom; the editor builds and edits a graph; pinning tests cover
   the gate and the entry.
5. **Generate: run a custom graph through the kernel.** One issue runs
   the graph as a recipe with the stage laws, the load limit and the
   verifier (section 4, gates 2 and 3). Depends on sub-issues 1 to 3.
   Done means: Generate on a valid custom graph produces a toolpath that
   passes the same gouge and collision checks as a built-in op; a graph
   the kernel refuses gives the named refusal and no toolpath.
6. **Post rule: multi-output groups and the wire body.** One issue adds
   the post refusal for a multi-output graph, the simulation-only mark
   and the wire tool-body rule (sections 5 and 6). Depends on
   sub-issue 5.
   Done means: a post that cannot write a multi-output graph refuses at
   the post step with a named diagnostic; the prototype is marked
   simulation only; the wire body passes the stock and collision checks;
   pinning tests cover the refusal and the wire rule.

## What this note does not decide

- The priority and the milestone of the sub-issues: the maintainer
  decides (#7691 body).
- The Rust names of the ports: each stage PR sets them (k0 note,
  section 4).
- The final refusal `const` names: the stage PRs and the sub-issue PRs set
  them (k0 note, section 8.1).

## Provenance

This note reads only repository documents and the repository's own code.
No HSMWorks material is used (Clean-Room Protocol).