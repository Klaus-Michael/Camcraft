use super::*;

/// v43: the ParamsDto grows the two 2D roughing kinds (M2.4 A). The
/// arms are NEW VARIANTS, not additive fields — a v42 build reading a
/// v43 file fails on the unknown variant by name, which is the honest
/// refusal; the bump makes it a version refusal before a serde one.
/// The kinds join the 2D mill's run in place (the ribbon's contiguity
/// law), so every registry index from the old Drill row up shifted by
/// two — the only numbers a v42 file carries by index are the ribbon
/// pins, and the ladder remaps them (the PostDto law seen from the
/// other side: names survive growth, indices need a rung).
/// v44: the same shape twice more (M2.4 B) — the ParamsDto grows the
/// Engrave/Chamfer2D/Circular arms, the ToolDto kind grammar the
/// `taper` word, and the three rows join the 2D mill's run after
/// Trace, so the ladder shifts every pin index from the old Drill row
/// up by three.
/// v45: the shape once more WITH the shift (M2.4 C) — the ParamsDto
/// grows the Bore/Thread arms and the two rows seat IN their sections'
/// runs (Thread closes Mill2D at 10, Bore joins Drilling at 12): the
/// partition law wants contiguous runs and the family law wants the
/// turning rows to stay the tail, so the rung steps the old Drill
/// index by +1 and everything from the old Pocket3D row up by +2.
/// v46: the pure step-up again (M2.5 A) — the Finish3D arm grows one
/// optional key (`steep_stepover`) and the pattern grammar grows two
/// words (steep_and_shallow, flat); no row moves, so no pin shifts —
/// an absent key decodes to the scallop law, exactly what every v45
/// file ran, and the new words cannot exist in one (the arrival law).
/// v47: the pure step-up again (M2.5 B) — the Finish3D arm grows one
/// optional key (`pencil_reference`) and the pattern grammar grows two
/// words (pencil, corner); no row moves, so no pin shifts — an absent
/// key decodes to "no reference ball named", exactly what every v46
/// file ran, and the new words cannot exist in one (the arrival law).
/// v48: the shape with the shift, one row (M2.5 E B) — the ParamsDto
/// grows the Deburr arm and the row seats IN the Mill3D run at 15
/// (the partition law wants contiguous sections, so the 5-Axis Contour
/// and everything after it slide +1): a v47 file cannot contain the
/// new variant (arrival law) and its pins name a table that moved.
/// v49: the pure step-up (M11.4 C) - the strategy grammar grows
/// `offset_rings`; no row moves, no pin shifts, absent words read as
/// before (the arrival law).
/// v50: operation labels and within-setup order become persisted. An old
/// reader must refuse the file rather than silently post in name order.
/// v51 (#196): a setup may carry its picked program offset
/// (`work_offset`, a G-word). Absent reads as the inferred law every v50
/// file posted with; an old reader must refuse the file rather than
/// silently post a picked G55 setup at G54.
/// v52 (#329): a work-offset height names no slot of its own - it reads
/// its setup's. Older files' per-height slots move onto their setup when
/// the setup agreed and refuse by name when not (`wcs_migrate`); an old
/// reader must refuse a v52 file rather than read `{"work_offset": {}}`.
/// v53 (#326): a setup may hold the part turned (`part_alignment`, a
/// rigid transform document -> setup frame). Absent reads as "as
/// modelled", so every v52 file loads unchanged; an old reader must
/// refuse a v53 file rather than machine a flipped setup unflipped.
/// v54 (#342): one WCS per setup - a setup names one WCS entity
/// (`"wcs": "<name>"`), and `work_offset` is only the word the post
/// writes for it. Each older setup keeps the origin of the slot it
/// posted; slots no setup posted are dropped with a load note
/// (`wcs_one`). An old reader must refuse a v54 file rather than read a
/// string where it expects a slot list.
/// v55 (#343): a setup may own its machine and post (`SetupDto::machine`
/// / `SetupDto::post`); absent follows the document's, so a v54 file
/// steps up unchanged. An old reader must refuse a v55 file rather than
/// post every setup on the document's machine.
/// v56 (#316): a setup may be placed relative to another
/// (`SetupDto::relative_to`), so a change of that setup's part alignment
/// carries into it. Absent links nothing, so a v55 file steps up
/// unchanged; a link naming no setup, or a loop of links, is corrupt. An
/// old reader must refuse a v56 file rather than let an edit of one
/// setup leave its re-clamp behind.
/// v57 (#320): a setup may pick where its stock comes from
/// (`SetupDto::stock_source`: its own, or what the setup before leaves).
/// Absent reads as #317's implicit rule, so a v56 file steps up and
/// simulates unchanged; an unknown word is corrupt. An old reader must
/// refuse a v57 file rather than sim a setup from the wrong stock.
/// v58 (#368): a tool may carry a modelled body (`body` on the tool,
/// `tool_body_wire`). Absent is the holder cylinder every v57 file
/// judged; an old reader must refuse a v58 file rather than drop the
/// body and judge the smaller cylinder in its place.
/// v59 (#1056): a mesh whose fidelity the file does not know carries
/// `fidelity_unknown`. A v58 file recorded none before #911 and cannot be
/// told apart from a later one, so every mesh of an older file without a
/// recorded chord loads marked (`fidelity_migrate`) and its operations are
/// refused at the post until the model is re-imported. An old reader must
/// refuse a v59 file rather than drop the mark and post them unchecked.
/// v60 (#902): the document's unit (`units`) is the unit every program
/// posts in, not only a display lens; a machine file's unit no longer
/// chooses it. An older file opens on the unit its programs posted in
/// (`units_migrate`, with a load note when its display changes); an old
/// reader must refuse a v60 file rather than post an inch document in
/// the machine file's mm.
/// v61 (#258): the document may state its program number and comment
/// (`program`). Absent is O0001 and the machine's name - what every
/// v60 file posted - so a v60 file steps up unchanged. An old reader
/// must refuse a v61 file rather than post the program as O0001, where
/// it could overwrite another program in the control's memory.
/// v62 (#1453): old readers must not discard a tap's thread hand.
/// v63 (#1557): a Drill, Bore or Thread may state its through-hole
/// break-through (`break_through`). Absent is the kind's default - what
/// every v62 file posted - so a v62 file steps up unchanged. An old
/// reader must refuse a v63 file rather than drop a stated break-through
/// and run the tip its default 1.0 mm past the floor, into what the
/// user kept it out of.
/// v64 (#2015): a tool's cutting data holds an `unknown` row and rows
/// may state a stepdown and a stepover; a setup's stock may state its
/// workpiece material. An old reader must refuse the file rather than
/// drop the rows or the stock material the feeds were picked by. A v63
/// file steps up unchanged: each tool's own rpm / feed is its `Unknown`
/// row (derived at read).
/// v65 (#2133): old readers must not discard the tilted frame basis version.
/// Version 64 and older tilts retain basis 0; new tilts state basis 1.
/// v66 (#1962): MachineDto stores AC trunnion chain order, pivot/offset
/// vectors, zero_offset, rollover, sign_convention, and `controller_rtcp`.
/// Absent reads as before (v65 steps up unchanged); an old reader must
/// refuse a v66 file rather than discard `controller_rtcp: false` and
/// emit G43.4 RTCP from tilt vectors.
/// v67 (#1720): a WCS row may record flipped axes (`flip`). Absent is
/// no flip - what every v66 file posted - so a v66 file steps up
/// unchanged. An old reader must refuse a v67 file rather than drop the
/// flip and post the setup in the unflipped frame.
/// v68 (#2441): Drill operations carry `break_through_from`
/// (`"full_diameter"` vs `"tip"`). Pre-v68 files with the key absent
/// migrate to `"tip"` so saved projects keep their posted depth, while
/// new drills default to `"full_diameter"` (adding the drill point
/// cone). An old reader must refuse a v68 file rather than ignore
/// `"break_through_from"` and drill shallow or pierce a fixture.
/// v69 (#1517): 2D Pocket no longer carries `strategy: adaptive` (moved
/// to `adaptive2d`), and migrated operations may carry `needs_review`
/// reasons naming turned-off un-carriable fields. Pre-v69 `Pocket` +
/// `Adaptive` files open as `Adaptive2D` (Spiral); older builds must
/// refuse v69 files rather than silently drop `needs_review` and post.
/// v70 (#2016): a tool may name its library holder (`holder` on the
/// tool) in place of a drawn `body`. Absent is what every older file
/// states: a `body` (a drawn copy of a library holder included) or the
/// holder cylinder, read and judged as before, so a v69 file steps up
/// unchanged. An old reader (including v0.22.0 at v62 and v69 builds)
/// must refuse a v70 file rather than drop the reference and judge the
/// smaller cylinder in its place.
/// v71 (#1862): a DXF profile is an entity row of kind `sketch`, placed
/// on the stock of a setup. A v70 file has none and steps up unchanged.
/// An old reader must refuse a v71 file rather than open a setup without
/// the profiles its operations cut.
/// v72 (#2463): a model may record the file it was imported from and that
/// file's SHA-256 (`source`): a linked model, imported again when the file
/// changes. Absent is not linked - what every v71 model was - so a v71
/// file steps up unchanged. An old reader must refuse a v72 file rather
/// than save a linked model back unlinked without a word.
/// v73 (#2055): an operation's `area` controls may state `"do_not_touch"`
/// protected faces/edges and standoff clearance. An old reader (up to v72)
/// must refuse the file rather than ignore the protection and cut across a
/// protected feature. A v72 file steps up unchanged with empty protection.
/// v74 (#1864): feature selections add `sketch_chain` and `sketch_layer`
/// variants on DXF profiles, and `Contour` adds `chain_overrides`
/// (absent is empty, so a v73 file steps up unchanged). An old reader
/// must refuse a v74 file rather than drop per-chain side or direction
/// overrides or reject sketch picks without explanation.
/// v75 (#3181): a machine can record its controller model, exact NC software,
/// installed options and tool-change procedure. A v74 file leaves them
/// unstated. Older readers must refuse v75 to prevent losing these facts.
/// v76 (#1890): a 3D Deburr `width` is the chamfer chord across the
/// edge, not the cone's setback at the edge's level, and Deburr adds
/// `break_mode`, `break_depth`, `break_profile` and `passes` (absent is
/// one Constant Width chamfer pass). A v75 width steps up by sqrt(2),
/// the chord of its setback on a 90-degree edge, so the cut depth stays.
/// An old reader must refuse a v76 file rather than read the chord as a
/// setback and cut each break sqrt(2) times deeper.
/// v77 (#3447): a setup may state its creation order (`order`), and the
/// program posts setups in that order. Absent sorts by name - what every
/// v76 file posted - so a v76 file steps up unchanged. An old reader must
/// refuse a v77 file rather than drop the order and post a setup before
/// the setup its datum comes from.
/// v78 (#2604): a stored machine may hold `reserved_tools`, the tool
/// numbers and names kept for a probe or a tool setter. Absent reserves
/// nothing, what every v77 machine was, so a v77 file steps up unchanged.
/// An old reader must refuse a v78 file rather than drop the reservations
/// and post a cutting tool at a reserved probe pocket.
/// v79 (#3368) is the tip-form conditional rung (its own const below).
/// v80 (#3153): a 2D Chamfer may select a positive `minimum_cone_radius`
/// (the tip offset). The zero default is omitted, so a v78/v79 Chamfer reads
/// and cuts exactly as before. v79 stays the #3368 tip-form step, which a
/// v80 reader reads as is. An old reader must refuse v80 rather than
/// drop a positive radius and post the old tip-on-wall cone.
/// v81 (#2772): the rotary kinds' operations may state their own
/// rotation axis (`stated_axis`, a direction through the setup's work
/// offset origin, overriding the machine's stated rotary line). Absent
/// is what every v80 file stated: follow the machine, else fit the axis
/// off the model - so a v78, v79 and v80 file steps up unchanged. An
/// old reader must refuse a v81 file rather than drop the statement
/// and turn the part about an axis the user never named.
/// v82 (#2826): the Rotary Flow operation arrives (`rotary_flow`, the
/// picked guide chains' kind, its heights read as ball-center radii
/// about the stated axis). No older file names the arm, so a v81 file
/// steps up unchanged. This step is a compatibility break: every file
/// this build writes says v82, and a v81 reader refuses the new files
/// (see the `BREAKING CHANGE` footer of the commit that stepped the
/// ladder). An old reader must refuse a v82 file rather than drop the
/// op it cannot read: the post would re-open a document whose flow
/// band op vanished without a word.
/// v83 (#4031): a tool may state its cutter hand (`cutter_hand`, right
/// M3 / left M4); absent is right-hand, what every v82 file cut. This
/// step is a compatibility break: every file this build writes says
/// v83, and a v82 reader refuses the new files (see the `BREAKING
/// CHANGE` footer of the commit that stepped the ladder). An old
/// reader must refuse a v83 file rather than drop a left hand and post
/// M3 for a cutter that must reverse.
/// v84 (#3645): the document's tool component table (`components`) and
/// each tool's component stack (`assembly`). Absent is none, what every
/// v83 file held. This step is a compatibility break: every file this
/// build writes says v84, and a v83 reader refuses the new files (see
/// the `BREAKING CHANGE` footer of the commit that stepped the ladder).
/// A v83 reader would drop the table and the stacks, and the next
/// component edit could not update the tools built from them.
/// v87 (#2774): a rotary operation may state its heights as radii about
/// the fitted axis (`clearance_r`, `retract_r`, `top_r`, `bottom_r`).
/// Absent is the Z-plane law every older file ran, so a v85 file steps
/// up unchanged. This step is a compatibility break: every file this
/// build writes says v87, and a v85 reader refuses the new files (see
/// the `BREAKING CHANGE` footer of the commit that stepped the ladder).
/// An old reader must refuse a v87 file rather than read only the Z
/// fields and post a clearance shape that does not match the stored
/// radii. Upstream main holds v85 for #3194's DXF recipe and the
/// conditional v86 for #3406's part-in-spindle sub-format; this rung
/// stands above both so no main reader can open a file with stated
/// radii and drop them on resave.
/// v85 (#3194): a DXF profile row may hold the `recipe` it was made
/// from (a rectangle, circle, obround or polygon by its dimensions).
/// Absent is no recipe, what every v84 profile was, so a v84 file steps
/// up unchanged. This step is a compatibility break: a v84 reader
/// refuses the new files (see the `BREAKING CHANGE` footer of the commit
/// that stepped the ladder). A v84 reader would drop the recipe, and
/// the profile could no longer be edited by its dimensions.
/// v86 (#3406), conditional: a setup holds the part in its spindle.
/// Older readers must refuse these files rather than discard the mode
/// and post an axial Drill with milling offsets and spindle direction.
/// This is a SUB-FORMAT step, not a ladder rung: a file that states
/// the mode writes v86, while the unconditional ladder stands above it.
/// A v85 reader refuses it either way.
/// v88 (#4627): the 3D and rotary finish kinds may state their chord
/// tolerance (`chord_tolerance`); absent is Auto - the quarter of the
/// cusp height every v84 file already fit its lines and arcs with,
/// byte for byte. No file below v88 states a chord, so nothing moves:
/// pure step-up, #2772's rung. The step is still a compatibility break:
/// an old reader would silently drop a stated chord and post moves
/// different from the ones the file's author saw, so every file this
/// build writes says v88 and a v87 reader refuses the new files (see
/// the `BREAKING CHANGE` footer of the commit that stepped the ladder).
/// The earlier draft of this PR took the v85 rung; main then took v85
/// (#3194), the conditional v86 (#3406) and #4379's v87 (radial
/// heights) - all three would read a stated chord away on resave, so
/// the merge-time refresh steps this field to v88, the next rung above
/// all of them.
pub const PROJECT_VERSION: u32 = 88;

/// The part-in-spindle step is a sub-format, not a ladder rung: a file
/// that states the mode writes v86, and `part_in_spindle_wire` still
/// writes it at this version or above. The unconditional ladder stands
/// at 88, above main's v87 radial-heights rung.
pub const PART_IN_SPINDLE_PROJECT_VERSION: u32 = 86;
const _: () = assert!(
    PART_IN_SPINDLE_PROJECT_VERSION < PROJECT_VERSION,
    "v86 is the part-in-spindle sub-format of #3406: the merged v88 ladder must stand above it"
);

/// v89 (#3592), conditional: a setup states its trunnion pivot or its
/// work datum. Older readers must refuse these files rather than discard
/// the mount and post the setup on the machine file's pivot, with the
/// work offset on the C platter centre: every coordinate in the wrong
/// place. Files without a mount keep the unconditional version. A v89
/// file is the v88 shape plus the two keys, which this build reads
/// natively (`apply.rs`).
pub const TRUNNION_MOUNT_PROJECT_VERSION: u32 = 89;
const _: () = assert!(
    PROJECT_VERSION < TRUNNION_MOUNT_PROJECT_VERSION,
    "v89 is the trunnion-mount step of #3592: step it past the other steps, or fold the mount into the unconditional ladder"
);

/// v90 (#4303), conditional: a 2D Contour holds a finish sequence
/// (`finish`) or a finish feed override (`finish_feed`). Older readers
/// must refuse these files rather than drop the records and post one
/// pass that takes the whole finish allowance at the rough feed. Files
/// without them keep the version they had. A finish file has the current
/// PROJECT_VERSION shape plus these records, and may also hold #3592's
/// trunnion keys (`apply.rs`). The step stands above v89 so that a v89
/// (trunnion-mount) reader refuses a finish file.
pub const CONTOUR_FINISH_PROJECT_VERSION: u32 = 90;
const _: () = assert!(
    CONTOUR_FINISH_PROJECT_VERSION > PROJECT_VERSION
        && CONTOUR_FINISH_PROJECT_VERSION > TRUNNION_MOUNT_PROJECT_VERSION,
    "the contour finish step of #4303 must stand above the unconditional project version and every other conditional step"
);

/// v91 (#4596), conditional: the document holds a persistent model group
/// (an entity of kind `model_group`). Older readers must refuse these
/// files with a version refusal, not fail on the unknown kind. Files
/// without a group keep the version they had. A group file has the
/// current PROJECT_VERSION shape plus the group rows, and may also hold
/// the v89 and v90 records (`apply.rs`). The step stands above v90 so
/// that each reader of an earlier step refuses a group file.
pub const MODEL_GROUP_PROJECT_VERSION: u32 = 91;
const _: () = assert!(
    MODEL_GROUP_PROJECT_VERSION > CONTOUR_FINISH_PROJECT_VERSION,
    "the model group step of #4596 must stand above every other conditional step"
);

/// v97 (#5455), conditional: a setup states its WCS origin from its
/// rotary pivot (`wcs_from_pivot`). Older readers must refuse these files
/// rather than discard the figure and judge the index swing about the
/// WCS origin, which can pass a turn that strikes the tool. Files without
/// the figure keep the version they had. A v97 file has the current
/// PROJECT_VERSION shape plus the key, and may also hold the v89, v90,
/// v91, v93, v94, v95 and v96 records (`apply.rs`). The step stands above
/// v96 so that each reader of an earlier step, the shared-geometry reader
/// included, refuses it. v95 is #4670's coarse-cause step and v96 is
/// #5985's shared geometry step on main.
pub use super::wcs_pick::DOC_WORK_OFFSET_PROJECT_VERSION;
pub const WCS_FROM_PIVOT_PROJECT_VERSION: u32 = 97;
const _: () = assert!(
    WCS_FROM_PIVOT_PROJECT_VERSION > super::shared_geometry_dto::SHARED_GEOMETRY_PROJECT_VERSION
        && WCS_FROM_PIVOT_PROJECT_VERSION > COARSE_CAUSE_PROJECT_VERSION
        && WCS_FROM_PIVOT_PROJECT_VERSION > PREDRILLED_ONLY_PROJECT_VERSION
        && WCS_FROM_PIVOT_PROJECT_VERSION > RETRACT_FEED_PROJECT_VERSION
        && WCS_FROM_PIVOT_PROJECT_VERSION > MODEL_GROUP_PROJECT_VERSION
        && WCS_FROM_PIVOT_PROJECT_VERSION > CONTOUR_FINISH_PROJECT_VERSION
        && WCS_FROM_PIVOT_PROJECT_VERSION > TRUNNION_MOUNT_PROJECT_VERSION,
    "the WCS-from-pivot step of #5455 must stand above every other conditional step"
);
// v97 is not the next ladder number either. If PROJECT_VERSION moves, a v97
// file (the v88 shape plus the key) would read as the new version and skip
// its migrations. Stop the build so that a person maps v97 again.
const _: () = assert!(
    PROJECT_VERSION == 88,
    "v97 (#5455) reads as the v88 shape: map the WCS-from-pivot step againwhen PROJECT_VERSION moves"
);

/// v93 (#4719), conditional: a 2D Pocket states an explicit vertical retract
/// feed. An older reader must refuse the file rather than silently dropping
/// the retract feed and posting rapid vertical retracts. Unset (`None`) keeps
/// the version the file has without it. A retract-feed file has the current
/// PROJECT_VERSION shape plus the key, and may also hold #3592's trunnion
/// keys, #4303's finish records and #4596's group rows (`apply.rs`). The
/// step stands above v91 so that a v89, v90 or v91 reader refuses a
/// retract-feed file. It skips v92, which no release wrote.
pub const RETRACT_FEED_PROJECT_VERSION: u32 = 93;
const _: () = assert!(
    RETRACT_FEED_PROJECT_VERSION > MODEL_GROUP_PROJECT_VERSION
        && RETRACT_FEED_PROJECT_VERSION > CONTOUR_FINISH_PROJECT_VERSION
        && RETRACT_FEED_PROJECT_VERSION > TRUNNION_MOUNT_PROJECT_VERSION,
    "the retract-feed step of #4719 must stand above every other conditional step"
);
// v93 is not the next ladder number. If PROJECT_VERSION moves, a v93 file
// (the v88 shape plus the key) would read as the new version and skip its
// migrations. Stop the build so that a person maps v93 again.
const _: () = assert!(
    PROJECT_VERSION == 88,
    "v93 (#4719) reads as the v88 shape: map the retract-feed step again when PROJECT_VERSION moves"
);

/// v94 (#1449), conditional: an operation asks "pre-drilled only"
/// (`links.approach.predrilled_only`). An older reader accepts v88 to v91
/// and v93, and ignores the unknown key: it would keep the pre-drilled
/// entry, drop the strict choice, and regenerate a helix, ramp or plunge in
/// material where the saved operation was refused. It must refuse the file
/// by its version instead. Files without the choice keep the version they
/// had. A v94 file has the current PROJECT_VERSION shape plus the key, and
/// may also hold the v89, v90, v91 and v93 records (`apply.rs`). The step
/// stands above v93 so that each reader of an earlier step, the retract-feed
/// reader included, refuses it. v92 is not a version of this build: no
/// release wrote it, and a v92 file is refused.
pub const PREDRILLED_ONLY_PROJECT_VERSION: u32 = 94;
/// #4670 (v95): conditional version when an entity carries a non-default
/// `coarse_cause` (`EvalCap` or `Unmeasured`).
pub const COARSE_CAUSE_PROJECT_VERSION: u32 = 95;
const _: () = assert!(
    COARSE_CAUSE_PROJECT_VERSION > PREDRILLED_ONLY_PROJECT_VERSION,
    "the coarse_cause step of #4670 must stand above v94"
);
const _: () = assert!(
    PREDRILLED_ONLY_PROJECT_VERSION > RETRACT_FEED_PROJECT_VERSION
        && PREDRILLED_ONLY_PROJECT_VERSION > MODEL_GROUP_PROJECT_VERSION
        && PREDRILLED_ONLY_PROJECT_VERSION > CONTOUR_FINISH_PROJECT_VERSION
        && PREDRILLED_ONLY_PROJECT_VERSION > TRUNNION_MOUNT_PROJECT_VERSION,
    "the pre-drilled only step of #1449 must stand above every other conditional step"
);
// v94 is not the next ladder number either. If PROJECT_VERSION moves, a v94
// file (the v88 shape plus the key) would read as the new version and skip
// its migrations. Stop the build so that a person maps v94 again.
const _: () = assert!(
    PROJECT_VERSION == 88,
    "v94 (#1449) reads as the v88 shape: map the pre-drilled only step again when PROJECT_VERSION moves"
);

/// v79 (#3368), a conditional step of the release it shipped in: only
/// a file that held a flat or ball taper tip said 79, and an older
/// reader had to refuse such a file rather than read the tip as sharp
/// (a sharp tip is a smaller tool than the real one, and a toolpath
/// planned for it can gouge). The ladder has since stepped past it
/// (#3153's v80, then #2772's v81): every file this build writes says
/// [`PROJECT_VERSION`], tip form or not, and a v79 file reads as the
/// v78 file it is, plus the tip keys this build reads natively.
///
/// The step is isolated here: [`written_project_version`] and
/// [`tip_form_read_version`]. To remove it, delete the two functions,
/// this const and [`NEWEST_PROJECT_VERSION`], and call sites read
/// `PROJECT_VERSION` again.
pub const TIP_FORM_PROJECT_VERSION: u32 = 79;
/// The newest version this build reads, including conditional steps.
pub const NEWEST_PROJECT_VERSION: u32 = {
    let ordinary = if TIP_FORM_PROJECT_VERSION > PROJECT_VERSION { TIP_FORM_PROJECT_VERSION } else { PROJECT_VERSION };
    let spindle = if PART_IN_SPINDLE_PROJECT_VERSION > ordinary { PART_IN_SPINDLE_PROJECT_VERSION } else { ordinary };
    let trunnion = if TRUNNION_MOUNT_PROJECT_VERSION > spindle { TRUNNION_MOUNT_PROJECT_VERSION } else { spindle };
    let finish = if CONTOUR_FINISH_PROJECT_VERSION > trunnion { CONTOUR_FINISH_PROJECT_VERSION } else { trunnion };
    let group = if MODEL_GROUP_PROJECT_VERSION > finish { MODEL_GROUP_PROJECT_VERSION } else { finish };
    let retract = if RETRACT_FEED_PROJECT_VERSION > group { RETRACT_FEED_PROJECT_VERSION } else { group };
    let predrilled = if PREDRILLED_ONLY_PROJECT_VERSION > retract { PREDRILLED_ONLY_PROJECT_VERSION } else { retract };
    let coarse = if COARSE_CAUSE_PROJECT_VERSION > predrilled { COARSE_CAUSE_PROJECT_VERSION } else { predrilled };
    let shared = super::shared_geometry_dto::SHARED_GEOMETRY_PROJECT_VERSION;
    let geometry = if shared > coarse { shared } else { coarse };
    super::ramp_limit_version::newest_with(super::setup_probe_wire::newest_above(super::thread_callouts_dto::newest_with(super::deep_peck_version::newest_with(super::contour_tab_version::newest_with(super::max_chip_load_version::newest_with(
        super::manual_load_version::newest_with(super::op_spindle_version::newest_with(super::edge_follow_dto::newest_above(geometry))),
    )))))) // #4095: v108, #6374: v109, #6645: v110, #5447: v112 last
};
const _: () = assert!(
    PROJECT_VERSION != TIP_FORM_PROJECT_VERSION,
    "v79 is the tip-form step of #3368: step PROJECT_VERSION past it, or fold the tip form into the unconditional ladder"
);

/// #3368: the version a save writes - [`TIP_FORM_PROJECT_VERSION`] when a
/// tool states a flat or ball taper tip and the ladder is still below it,
/// else [`PROJECT_VERSION`].
#[must_use]
pub fn written_project_version(holds_tip_form: bool) -> u32 {
    if holds_tip_form { PROJECT_VERSION.max(TIP_FORM_PROJECT_VERSION) } else { PROJECT_VERSION }
}

/// #3368: a v79 tip-form file reads as the v78 file it is (plus the tip
/// keys, which the ladder reads natively now that it has stepped past
/// v79 - and which a v78-only reader reads as absent = sharp, so the
/// older reader refuses the file it cannot read whole).
#[must_use]
pub fn tip_form_read_version(version: u32) -> u32 {
    if version == TIP_FORM_PROJECT_VERSION && TIP_FORM_PROJECT_VERSION > PROJECT_VERSION {
        PROJECT_VERSION
    } else {
        version
    }
}
#[derive(Debug, thiserror::Error)]
pub enum ProjectError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("unsupported project version {0} (this build writes {PROJECT_VERSION})")]
    UnsupportedVersion(u32),
    #[error("malformed project file: {0}")]
    Corrupt(String),
    /// #329: an older file whose operations measured from different work
    /// offsets inside one setup - opening it would re-point a zero.
    #[error(
        "work offsets disagree - since project v52 a setup's work offset is program zero for \
         every operation in it, and opening this file would silently re-point an operation. \
         Make each setup's operations measure from one offset (in the release that wrote the \
         file), then reopen:\n{0}"
    )]
    WorkOffsetConflict(String),
}

#[derive(Serialize, Deserialize)]
pub struct ProjectFile {
    pub version: u32,
    /// The document's unit ("mm" | "in"), v8+: the display lens, and
    /// since v59 (#902) the unit every program posts in. Absent means
    /// millimeters - exactly what every pre-v8 file displayed, so the
    /// serde default is itself the whole migration. A millimeter document
    /// omits the field (byte-shape of the pre-v8 files, plus the stamp).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub units: Option<String>,
    /// The document's machine (M2.3 C), v19+. An absent key means no
    /// machine was ever loaded - exactly what every v18 file meant,
    /// since the checker did not exist to read one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub machine: Option<MachineDto>,
    /// The document's explicit active-setup choice (M3.2 A), v21+. An
    /// absent key means no choice was ever made, which resolves to the
    /// first setup by name - what every v20 document did. A name that
    /// matches no setup row is legal, not corrupt: it reads through the
    /// same existence fallback the live singleton does (the fallback that
    /// also protects an undo of `DeleteSetup` mid-history).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_setup: Option<String>,
    /// The document's post script (M3.3 A/B), v23+. An absent key
    /// means the default post - what every v22 file ran, since the
    /// registry then held one script. `{"file": path}` names a user
    /// `.cps`; `{"named": name}` picks a shipped registry entry BY
    /// NAME (stage B grew the registry to five, and an index into it
    /// would make a re-order silently change a saved document's post -
    /// names survive growth, indices don't). Chosen values are stored
    /// as chosen: opening does not re-validate (the `SelectPost`
    /// constructor did), and a script that went missing - file or
    /// registry name - refuses by name at post time, never silently
    /// falling back (`script_source`'s law).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub post: Option<PostDto>,
    /// #6542: who chose the document's post (`machine`, `user` or `default`). Written only
    /// when it differs from what a file without the key reads as, so an older file saves
    /// as it was; an older reader ignores the key and keeps the post.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub post_source: Option<String>,
    /// The post options (issue #34): absent is every default - what
    /// every earlier document means - so the default writes no key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub post_options: Option<PostOptionsDto>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fixture_clearance_threshold: Option<crate::fixture_clearance::FixtureClearanceThreshold>,
    // Legacy v41 `theme` key is ignored on read (user preference since #877).
    /// The ribbon's pinned kinds (M6.2), v42+: registry indices in pin
    /// order. An absent key pins nothing - what every v41 document is,
    /// since the ribbon could not pin then. The indices ride the
    /// table: an append never disturbs them (the row order IS the
    /// product order, the combo law), and a mid-run insert shifts them
    /// in the version ladder - v43's rung maps idx >= 5 to idx + 2 and
    /// v44's maps idx >= 7 to idx + 3, each for its kinds' place in
    /// the 2D mill's run - so a pinned row keeps
    /// naming the kind it named when it was saved. Out-of-range ones
    /// drop at read (`pinned_of`), so a document pinned on a larger
    /// table still opens, showing only the kinds this build can name.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pinned: Vec<usize>,
    /// The document's workpiece material (M13.2), additive (no version
    /// step): the cutting-data table's word. An absent key states no
    /// material - what every older document was - and states nothing
    /// a check could read; an unknown word refuses the file by name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material: Option<String>,
    /// "Skip pauses and homes" at post (#110), additive (no version
    /// step): an absent key is off - what every older document posted.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub skip_stops: bool,
    /// "One file per operation" at post (#111), additive like
    /// `skip_stops`: an absent key is one combined program.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub per_op_files: bool,
    /// The program number and comment (#258), v61+: absent states
    /// neither - O0001 and the machine's name, what every older file
    /// posted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub program: Option<ProgramDto>,
    /// Per-operation smoothing at post (#616), additive like
    /// `skip_stops`: an absent key is off - no smoothing words.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub smoothing: bool,
    /// Explain G-code at post (#1386), additive like `smoothing`: an
    /// absent key is off - no explanatory comments.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub explain: bool,
    /// #3645 (v84): the document's tool component table, one row for
    /// each id (`component_wire`). Absent is no table - every older file.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub components: Vec<super::component_wire::ComponentDto>,
    /// #6132 (v99): the document's work offset when no setup is declared.
    /// Absent is offset 1 (every older file).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub work_offset: Option<String>,
    pub entities: Vec<EntityDto>,
}

#[path = "post_dto.rs"]
mod post_dto;
pub use post_dto::{PostOptionsDto, ProgramDto};

/// The file mirror of the `MachineDef` singleton: the parsed machine
/// and the `.mch` path it came from, kept for display so opening a
/// project restates where the setup's numbers live. `Machine` is
/// serde-transparent (our own struct, our own field semantics).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct MachineDto {
    pub path: String,
    pub machine: crate::machine::Machine,
}

/// What an entity is, in file terms. Absent means `Model` (the only kind
/// v1 and early v2 files could hold).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum EntityKind {
    Model,
    Stock,
    Wcs,
    Tool,
    Operation,
    Setup,
    /// A Pause / Home entry of the operation list (#155).
    Entry,
    /// A pattern folder of the operation list (#3012).
    Pattern,
    /// A persistent Browser group over ordinary part models (#4596).
    #[serde(rename = "model_group")]
    ModelGroup,
    /// A DXF profile placed on a setup's stock (#1862).
    Sketch,
    /// A shared geometry: a named pick list (#5985).
    Geometry,
}

/// The file mirror of `StockShape`, kept separate so the domain enum can
/// evolve without editing the persistence contract.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum StockDto {
    Box { dx: f64, dy: f64, dz: f64 },
    Cylinder { diameter: f64, height: f64 },
    FromModel { source: String },
}

impl StockDto {
    pub(super) fn from_shape(shape: &StockShape) -> Self {
        match shape {
            StockShape::Box { dx, dy, dz } => StockDto::Box {
                dx: *dx,
                dy: *dy,
                dz: *dz,
            },
            StockShape::Cylinder { diameter, height } => StockDto::Cylinder {
                diameter: *diameter,
                height: *height,
            },
            StockShape::FromModel { source } => StockDto::FromModel {
                source: source.clone(),
            },
        }
    }

    pub(super) fn to_shape(&self) -> StockShape {
        match self {
            StockDto::Box { dx, dy, dz } => StockShape::Box {
                dx: *dx,
                dy: *dy,
                dz: *dz,
            },
            StockDto::Cylinder { diameter, height } => StockShape::Cylinder {
                diameter: *diameter,
                height: *height,
            },
            StockDto::FromModel { source } => StockShape::FromModel {
                source: source.clone(),
            },
        }
    }
}

/// The file mirror of `tools::Tool`; same reason as `StockDto`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct ToolDto {
    pub kind: ToolKindDto,
    pub diameter: f64,
    pub corner_r: f64,
    /// M1.6 additions: absent from a v9 file, serde-defaults to the
    /// inert 0.0 both fields were behaviorally equal to before.
    #[serde(default)]
    pub tip_angle: f64,
    /// #987 addition, additive (no version step): a thread mill's form.
    /// Absent from every older file and written only when it is not the
    /// ISO 60-degree form; absent is that form. A word with no depth law
    /// is refused at the read, by name. An older build reads a Whitworth
    /// mill as a 55-degree ISO record and refuses its Thread operation.
    #[serde(default, skip_serializing_if = "camcraft_tools::thread_form::ThreadForm::is_iso60")]
    pub thread_form: camcraft_tools::thread_form::ThreadForm,
    #[serde(default)]
    pub pitch: f64,
    /// #894 addition, additive (no version step): a single-form thread
    /// mill's finest pitch. Absent from every older file and written
    /// only when set; absent is the inert 0.0 every other kind means.
    /// #3662: on a single-form mill an ABSENT key reads as its one pitch
    /// (a converter that read only the tooth); a stated 0 stays 0, so
    /// the sanity law refuses it by name as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pitch_min: Option<f64>,
    /// Tap thread hand; older tools default to right-hand.
    #[serde(default, skip_serializing_if = "camcraft_tools::thread_hand::ThreadHand::is_right")]
    pub thread_hand: camcraft_tools::thread_hand::ThreadHand,
    /// #4031 (v83): the cutter's hand (right M3, left M4); older tools
    /// default to right-hand. Written only when left.
    #[serde(default, skip_serializing_if = "camcraft_tools::cutter_hand::CutterHand::is_right")]
    pub cutter_hand: camcraft_tools::cutter_hand::CutterHand,
    /// M5.2 addition (v33): absent from any older file, serde-defaults
    /// to the inert 0.0 every mill kind already meant - the `tip_angle`
    /// / `pitch` law restated.
    #[serde(default)]
    pub nose_radius: f64,
    /// M5.2 addition (v35): absent from any older file, serde-defaults
    /// to the inert 0.0 every non-blade kind already meant - the same
    /// law a third time.
    #[serde(default)]
    pub width: f64,
    pub flute_len: f64,
    pub shank_d: f64,
    pub shank_len: f64,
    pub holder_d: f64,
    pub holder_len: f64,
    pub material_group: String,
    pub rpm: f64,
    pub feed: f64,
    /// M13.2 additions, additive (no version step): absent from any
    /// older file, serde-defaults to "not stated" - exactly what every
    /// tool of an older file was, since nothing then read either.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_material: Option<ToolMaterialDto>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flutes: Option<u32>,
    /// M11.3 addition: absent from every older file (and written only
    /// when false), serde-defaults to the centre-cutting tool every
    /// earlier tool was taken to be - no version step.
    #[serde(default = "centre_cutting", skip_serializing_if = "is_centre_cutting")]
    pub center_cutting: bool,
    /// #221 / #2442 addition: the controller's tool number (`T..` / `H..`).
    /// Legacy files without it are frozen to their 1-based name-sorted list
    /// position on load so adding or deleting tools later never shifts them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<u32>,
    /// #368 (v58): the tool's modelled body. Absent is none - the
    /// holder cylinder, what every older tool judged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<super::tool_body_wire::ToolBodyDto>,
    /// #2016 (v70): the library holder the tool sits in, by reference
    /// (`tool_body_wire::HolderRefDto`). Written in place of `body`,
    /// never beside it; the body is drawn from the named entry on
    /// load. An entry this build's library does not hold refuses the
    /// file by name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub holder: Option<super::tool_body_wire::HolderRefDto>,
    /// #93 slice 2, additive (no version step): the tool's drawn
    /// cutter outline, `[z, r, arc]` per point tip-up. Absent is the
    /// outline its numbers draw - every older file. A reader that
    /// predates it skips the key and shows that outline: display only,
    /// nothing a generator or law reads changes. A present outline
    /// that disagrees with the tool's numbers refuses the file by name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cutter: Option<Vec<[f64; 3]>>,
    /// #630 addition, additive (no version step): the lathe tool
    /// orientation (LinuxCNC 1-9). Absent from every older file and
    /// written only when stated; absent reads as the kind's default
    /// (`orientation::default_for`) - 2 for a turning insert, 3 for a
    /// boring bar. An out-of-range code is refused at read by the
    /// tool sanity law (`validate`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub orientation: Option<u8>,
    /// #898 catalog facts, additive (no version step): each key is
    /// written only when stated, so a tool without them saves byte for
    /// byte as before, and an older build reads a file that has them by
    /// skipping the keys (it keeps no unknown-key refusal on a tool).
    /// Display data: the advisory ramp law (#5447) reads `max_ramp_deg`; no other law or generator does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part_number: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vendor: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coating: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub helix_deg: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_ramp_deg: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    /// #890 cutting data per workpiece material, additive (no version
    /// step): written only when the tool states a row, so a tool with
    /// just its one rpm/feed saves byte for byte as before. An older
    /// build skips the key and keeps the tool's own rpm/feed - exactly
    /// the numbers it posted - losing only the table on its next save.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cutting_data: Vec<super::CuttingRowDto>,
    /// #891 addition, additive (no version step): the turning cutting
    /// data (surface speed m/min, feed mm/rev, max-rpm clamp). Absent
    /// from every older file and written only when stated; absent
    /// reads as unstated - the turning ops post the tool's rpm (G97).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turning: Option<camcraft_tools::turning_data::TurningData>,
    /// #1152 addition, additive (no version step): a sinker body
    /// electrode's section, mm about the burn point. Absent from every
    /// older file and written only when stated. An older build skips
    /// the key and reads the electrode as the rectangle of its two
    /// sizes - the outline's bounds, so never a smaller electrode.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub outline: Vec<[f64; 2]>,
    /// #3368: a chamfer mill's tip form and tip diameter. Absent is a
    /// sharp tip, what every older file meant; written only for a flat
    /// or ball tip. Such a file says [`TIP_FORM_PROJECT_VERSION`], so an
    /// older build refuses it and never reads the tip as sharp.
    #[serde(default, skip_serializing_if = "camcraft_tools::taper::TaperTip::is_sharp")]
    pub tip_form: camcraft_tools::taper::TaperTip,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub tip_diameter: f64,
    /// #3369: a form mill's outline, pilot and preset. Only the
    /// `form_mill` kind states it, and an older build refuses that word,
    /// so no version step is needed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub form: Option<camcraft_tools::form_mill::FormSpec>,
    /// #6120: indexable milling cutter facts (additive; absent on solid tools).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub indexable: Option<camcraft_tools::milling_cutter::IndexableFacts>,
    /// #7127: the tool is loaded by hand, never by the changer. Written
    /// only when true; such a file steps to the conditional
    /// `MANUAL_LOAD_PROJECT_VERSION`, so an older reader refuses it and
    /// never posts a changer call for the tool.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub manual_load: bool,
    /// #6137: the stated maximum chip load, mm per tooth. Written only
    /// when stated; such a file steps to `MAX_CHIP_LOAD_PROJECT_VERSION`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_chip_load: Option<f64>,
    /// #3645 (v84): the tool's component stack (`assembly_wire`), whose
    /// ids name rows of the file's `components` table. Absent is no
    /// stack - every older tool. The derived record and body are the
    /// keys above, saved as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assembly: Option<Vec<super::assembly_wire::LinkDto>>,
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

fn centre_cutting() -> bool {
    true
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_centre_cutting(v: &bool) -> bool {
    *v
}

/// The file mirror of `cutting::ToolMaterial` (M13.2): a word, so an
/// unknown one is a named refusal at read.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ToolMaterialDto {
    Hss,
    Carbide,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ToolKindDto {
    EndMill,
    BallNose,
    BullNose,
    Drill,
    Tap,
    Bore,
    /// The turning insert (M5.2 A): a new word in the kind grammar -
    /// v32 files never carried it, so no migration is needed, exactly
    /// as `bore` needed none at its arrival.
    Turning,
    /// The grooving/parting blade (M5.2 C): the same arrival law -
    /// v34 files never carried the word, and the `width` key it
    /// needs serde-defaults to the inert 0.0 every other kind means.
    Groove,
    /// The threading insert (M5.2 D): the same arrival law again -
    /// v35 files never carried the word, and the `width` +
    /// `tip_angle` keys it reads both serde-default to the inert
    /// 0.0 every other kind means.
    Thread,
    /// The form gauge (M5.2 E2): the same arrival law - v37 files
    /// never carried the word, and it reads the `width` +
    /// `nose_radius` keys both already filed, the crown taking the
    /// nose circle's place in the row for this kind alone.
    Form,
    /// The chamfer mill's cone (M2.4 B): the same arrival law - v43
    /// files never carried the word, and the `tip_angle` key it reads
    /// (the cone's INCLUDED angle, the Drill's law restated) has been
    /// filed since v10.
    Taper,
    /// The touch probe (#108): an additive word in the v50 grammar - no
    /// older file names it, so no rung is needed to read one.
    Probe,
    /// The plasma torch (#670): additive in the same way - no older
    /// file names it.
    Torch,
    Waterjet,
    /// #4081: a laser head; its `diameter` is the beam kerf.
    Laser,
    /// The sinker electrode (#541): additive in the same way.
    Electrode,
    /// The thread mills (#894): additive words - no older file names
    /// them. The single-form kind reads the `pitch_min` key beside
    /// `pitch`.
    ThreadMill,
    ThreadMillSingle,
    /// Wire EDM wire (#2011): additive in the same way.
    Wire,
    /// The undercut cutters (#1444): additive words - no older file
    /// names them. They read the shared keys: `diameter` the head,
    /// `flute_len` its height, `shank_d` and `shank_len` the neck,
    /// `tip_angle` the dovetail's flank angle.
    TSlot,
    Keyseat,
    Dovetail,
    Lollipop,
    /// The form mill (#3369): an additive word - an older build refuses
    /// it by name, so it never reads the outline as another tool. The
    /// outline rides the `form` key.
    FormMill,
    /// The hole kinds (#3573, #897): additive words, an older build refuses them by name. They
    /// read the shared keys: `tip_angle`, `tip_diameter` and `width`.
    Reamer, Counterbore, SpotDrill, CenterDrill,
}

impl ToolDto {
    pub(super) fn from_tool(t: &Tool) -> Self {
        ToolDto {
            kind: match t.kind {
                ToolKind::EndMill => ToolKindDto::EndMill,
                ToolKind::BallNose => ToolKindDto::BallNose,
                ToolKind::BullNose => ToolKindDto::BullNose,
                ToolKind::Drill => ToolKindDto::Drill,
                ToolKind::Tap => ToolKindDto::Tap,
                ToolKind::Bore => ToolKindDto::Bore,
                ToolKind::Turning => ToolKindDto::Turning,
                ToolKind::Groove => ToolKindDto::Groove,
                ToolKind::Thread => ToolKindDto::Thread,
                ToolKind::Form => ToolKindDto::Form,
                ToolKind::Taper => ToolKindDto::Taper,
                ToolKind::Probe => ToolKindDto::Probe,
                ToolKind::Torch => ToolKindDto::Torch,
                ToolKind::Waterjet => ToolKindDto::Waterjet,
                ToolKind::Laser => ToolKindDto::Laser,
                ToolKind::Electrode => ToolKindDto::Electrode,
                ToolKind::ThreadMill => ToolKindDto::ThreadMill,
                ToolKind::ThreadMillSingle => ToolKindDto::ThreadMillSingle,
                ToolKind::Wire => ToolKindDto::Wire,
                ToolKind::TSlot => ToolKindDto::TSlot,
                ToolKind::Keyseat => ToolKindDto::Keyseat,
                ToolKind::Dovetail => ToolKindDto::Dovetail,
                ToolKind::Lollipop => ToolKindDto::Lollipop,
                ToolKind::FormMill => ToolKindDto::FormMill,
                ToolKind::Reamer => ToolKindDto::Reamer, ToolKind::Counterbore => ToolKindDto::Counterbore,
                ToolKind::SpotDrill => ToolKindDto::SpotDrill, ToolKind::CenterDrill => ToolKindDto::CenterDrill,
            },
            diameter: t.diameter,
            corner_r: t.corner_r,
            tip_angle: t.tip_angle,
            thread_form: t.thread_form,
            pitch: t.pitch,
            // Written only when set, as before #3662 (0 is absent).
            pitch_min: (t.pitch_min != 0.0).then_some(t.pitch_min),
            thread_hand: t.thread_hand,
            cutter_hand: t.cutter_hand,
            nose_radius: t.nose_radius,
            width: t.width,
            flute_len: t.flute_len,
            shank_d: t.shank_d,
            shank_len: t.shank_len,
            holder_d: t.holder_d,
            holder_len: t.holder_len,
            material_group: t.material_group.clone(),
            rpm: t.rpm,
            feed: t.feed,
            tool_material: t.tool_material.map(|m| match m {
                crate::tools::ToolMaterial::Hss => ToolMaterialDto::Hss,
                crate::tools::ToolMaterial::Carbide => ToolMaterialDto::Carbide,
            }),
            flutes: t.flutes,
            center_cutting: t.center_cutting,
            number: None,
            body: None,
            holder: None,
            cutter: None,
            orientation: t.orientation,
            part_number: t.catalog.part_number.clone(),
            vendor: t.catalog.vendor.clone(),
            coating: t.catalog.coating.clone(),
            helix_deg: t.catalog.helix_deg,
            max_ramp_deg: t.catalog.max_ramp_deg,
            notes: t.catalog.notes.clone(),
            cutting_data: super::cutting_rows_dto::rows_to_write(&t.cutting, t.rpm, t.feed),
            turning: t.turning,
            outline: t.outline.clone(),
            tip_form: t.tip_form,
            tip_diameter: t.tip_diameter,
            form: t.form.clone(),
            indexable: t.indexable.clone(),
            manual_load: t.manual_load,
            max_chip_load: t.max_chip_load,
            assembly: None,
        }
    }

    /// #2015: read in the canonical form - a tool's own rpm / feed are
    /// its `Unknown` row (every older file, and every row the writer left
    /// out as derived). The running numbers are read as written.
    pub(super) fn to_tool(&self) -> Tool {
        let mut tool = self.tool_as_written();
        camcraft_tools::cutting_rows::canonical(&mut tool);
        // #3369: a preset form that states no points (a catalogue entry)
        // reads as the points its preset writes.
        camcraft_tools::form_mill::fill(&mut tool);
        // #3662: a single-form thread mill whose definition has no
        // `pitch_min` key reads as a range of its one pitch (never wider).
        if self.pitch_min.is_none() {
            camcraft_tools::thread_mill::read_unstated_range(&mut tool);
        }
        tool
    }

    fn tool_as_written(&self) -> Tool {
        Tool {
            kind: match self.kind {
                ToolKindDto::EndMill => ToolKind::EndMill,
                ToolKindDto::BallNose => ToolKind::BallNose,
                ToolKindDto::BullNose => ToolKind::BullNose,
                ToolKindDto::Drill => ToolKind::Drill,
                ToolKindDto::Tap => ToolKind::Tap,
                ToolKindDto::Bore => ToolKind::Bore,
                ToolKindDto::Turning => ToolKind::Turning,
                ToolKindDto::Groove => ToolKind::Groove,
                ToolKindDto::Thread => ToolKind::Thread,
                ToolKindDto::Form => ToolKind::Form,
                ToolKindDto::Taper => ToolKind::Taper,
                ToolKindDto::Probe => ToolKind::Probe,
                ToolKindDto::Torch => ToolKind::Torch,
                ToolKindDto::Waterjet => ToolKind::Waterjet,
                ToolKindDto::Laser => ToolKind::Laser,
                ToolKindDto::Electrode => ToolKind::Electrode,
                ToolKindDto::ThreadMill => ToolKind::ThreadMill,
                ToolKindDto::ThreadMillSingle => ToolKind::ThreadMillSingle,
                ToolKindDto::Wire => ToolKind::Wire,
                ToolKindDto::TSlot => ToolKind::TSlot,
                ToolKindDto::Keyseat => ToolKind::Keyseat,
                ToolKindDto::Dovetail => ToolKind::Dovetail,
                ToolKindDto::Lollipop => ToolKind::Lollipop,
                ToolKindDto::FormMill => ToolKind::FormMill,
                ToolKindDto::Reamer => ToolKind::Reamer, ToolKindDto::Counterbore => ToolKind::Counterbore,
                ToolKindDto::SpotDrill => ToolKind::SpotDrill, ToolKindDto::CenterDrill => ToolKind::CenterDrill,
            },
            diameter: self.diameter,
            corner_r: self.corner_r,
            tip_angle: self.tip_angle,
            thread_form: self.thread_form,
            pitch: self.pitch,
            pitch_min: self.pitch_min.unwrap_or(0.0),
            thread_hand: self.thread_hand,
            cutter_hand: self.cutter_hand,
            nose_radius: self.nose_radius,
            width: self.width,
            flute_len: self.flute_len,
            shank_d: self.shank_d,
            shank_len: self.shank_len,
            holder_d: self.holder_d,
            holder_len: self.holder_len,
            material_group: self.material_group.clone(),
            rpm: self.rpm,
            feed: self.feed,
            tool_material: self.tool_material.map(|m| match m {
                ToolMaterialDto::Hss => crate::tools::ToolMaterial::Hss,
                ToolMaterialDto::Carbide => crate::tools::ToolMaterial::Carbide,
            }),
            flutes: self.flutes,
            center_cutting: self.center_cutting,
            orientation: self.orientation,
            // Read trimmed, so a hand-edited padded string loads.
            catalog: camcraft_tools::catalog_fields::ToolCatalog {
                part_number: self.part_number.clone(),
                vendor: self.vendor.clone(),
                coating: self.coating.clone(),
                helix_deg: self.helix_deg,
                max_ramp_deg: self.max_ramp_deg,
                notes: self.notes.clone(),
            }
            .normalized(),
            cutting: self.cutting_data.iter().map(|r| r.to_row()).collect(),
            turning: self.turning,
            outline: self.outline.clone(),
            tip_form: self.tip_form,
            tip_diameter: self.tip_diameter,
            form: self.form.clone(),
            indexable: self.indexable.clone(),
            manual_load: self.manual_load,
            max_chip_load: self.max_chip_load,
        }
    }
}
