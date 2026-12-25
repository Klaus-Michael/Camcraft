//! The tool law's table half (M10.1 A): which cutter kinds each operation
//! kind can machine with, as named sets the `KindInfo` rows point at.
//!
//! Provenance: machine-tool handbook practice (flat-floor milling, ball
//! finishing, cone chamfering, drill/tap/bore cycle tooling, lathe insert
//! and blade families) read against our own generators' tool doors. No
//! vendor material consulted.
//!
//! The table gates the FAMILY match only. The generators' own shape
//! refusals (Finish3D's ball door, the chamfer's cone door, the lathe
//! kinds' blade doors, the thread mill's pitch door) stay exactly where
//! they are - this table names what may be offered, the generator still
//! judges the cutter it is handed. Where a row was ambiguous the set is
//! the narrower one: what the generator actually reads.

use crate::tools::ToolKind;

use super::KindInfo;

/// Flat-floor 2D kinds (Face, Contour, Pocket, Slot, 2D Adaptive, 2D
/// Offset, Circular, the milled Bore): the kernels read one diameter as
/// a flat-bottomed cylinder standing on the floor plane. A bull nose is
/// that cylinder with a corner radius (the everyday roughing form); a
/// ball would scallop the floor the kind promises flat.
pub const FLAT_MILLS: &[ToolKind] = &[ToolKind::EndMill, ToolKind::BullNose];

/// The Slot (#4741): the flat-floor family, and a ball for a slot whose
/// floor is round (a stated floor radius). Which of the two a given slot
/// takes is the floor law's question (`slot_floor`), asked when the
/// operation is made or re-tooled and again at generation.
pub const SLOT_MILLS: &[ToolKind] = &[ToolKind::EndMill, ToolKind::BullNose, ToolKind::BallNose];

/// Centerline kinds (Trace, Engrave): the tool's center rides ON the
/// line at the authored depth and the tangency laws stand down, so any
/// mill form cuts what it is - the cone (V-bit) is the engraving tool.
pub const CENTERLINE: &[ToolKind] = &[
    ToolKind::EndMill,
    ToolKind::BallNose,
    ToolKind::BullNose,
    ToolKind::Taper,
];

/// Cone-on-the-edge kinds (2D Chamfer, Deburr): the generatrix lies on
/// the break, read off `tip_angle` - the chamfer mill. #3369: the form
/// mill is in the family for the edge form work, and every door refuses
/// it by name until a generator reads its outline (`tool_gate`).
pub const CONE: &[ToolKind] = &[ToolKind::Taper, ToolKind::FormMill];

/// The 2D Chamfer's tools (#897): the cone kinds, and a spot drill, whose
/// point is the same cone with no flat - one 90 degree head spots a hole
/// and breaks its mouth as ONE tool number. The Deburr and the others
/// stay on [`CONE`].
pub const CHAMFER_2D: &[ToolKind] = &[ToolKind::Taper, ToolKind::FormMill, ToolKind::SpotDrill];

/// The helical thread mill (#894): the multi-form and single-form
/// thread-mill kinds and nothing else. A Tap is a rigid tap - one
/// helical orbit of it is a crash - so the Tap-as-thread-mill reading
/// of M2.4 C is gone; an operation that still mounts one names it.
pub const THREAD_MILL: &[ToolKind] = &[ToolKind::ThreadMill, ToolKind::ThreadMillSingle];

/// The drilling cycles, Z or cross (live tooling on a mill-turn): the
/// cycle the tool expands into - a drill drills (plain/peck/deep and a
/// user-chosen spot), a tap taps, a boring bar bores, a reamer reams
/// and a counterbore plunges once (#3573). A spot drill (#897) takes the
/// two spot cycles; a center drill is named here too, and every cycle
/// refuses it by name until the checks read its pilot. A chamfer mill with
/// a sharp point spots, on Auto too, and runs no other cycle (#5776, the
/// kernel's `spot_cone`), so one 90 degree head spots and chamfers
/// under one tool number. It is last: the catalog hint suggests a drill.
pub const HOLE_CYCLES: &[ToolKind] = &[
    ToolKind::Drill,
    ToolKind::Tap,
    ToolKind::Bore,
    ToolKind::Reamer,
    ToolKind::Counterbore,
    ToolKind::SpotDrill,
    ToolKind::CenterDrill,
    ToolKind::Taper,
];

/// The 3D rough ladder (3D Pocket): planes cut with a cylinder of the
/// tool's diameter. Every mill form at the same tip sits inside that
/// cylinder, so each leaves material rather than taking it - roughing
/// takes all three.
pub const ROUGH_MILLS: &[ToolKind] = &[ToolKind::EndMill, ToolKind::BallNose, ToolKind::BullNose];

/// The tangent-locus kinds (3D Finish and the whole multi-axis run): the
/// path is a sphere's support scan, and every one of these generators
/// refuses a non-ball at its door - the table says the same, earlier.
pub const BALL: &[ToolKind] = &[ToolKind::BallNose];

/// Swarf and Advanced Swarf (#7520): the side of the tool cuts the wall,
/// so a flat end mill and a bull nose are the normal tools, beside the
/// ball. The ball locus is the flank contact for them too: the cylinder
/// stands tangent along the ruling where the sphere does, and the
/// pivot law stands its end face at the ball's foot. What a sphere does
/// not see (the rim and corner of a tilted flat tool) the verifier
/// reads on the real shape (`verify::finish`, law (f)); a pose it
/// cannot judge holds the post by name. The other multi-axis kinds
/// stay on [`BALL`] until their generators are shown right for a flat
/// tool (#7520 follow-up).
pub const SWARF: &[ToolKind] = &[ToolKind::BallNose, ToolKind::EndMill, ToolKind::BullNose];

/// Rotary Parallel (#7523, the rotary half's first slice): the ball, and
/// a flat end mill or a bull nose seated on the ball's passes by their
/// own drop along the radial (`multiaxis::rotary_parallel_shaped`). The
/// options that slice does not prove for them refuse by name at the
/// generator; the other rotary kinds stay on [`BALL`].
pub const ROTARY_PARALLEL: &[ToolKind] = &[ToolKind::BallNose, ToolKind::EndMill, ToolKind::BullNose];

/// The generator door of the rotary twins (#7523): None for a ball (the
/// kinds as they were), the cutter for a flat end mill or a bull nose on
/// Rotary Parallel, and a refusal by name for anything else.
pub(super) fn rotary_twin_cutter(
    is_contour: bool,
    tool: &crate::tools::Tool,
    tool_name: &str,
) -> Result<Option<crate::multiaxis::ShapedCutter>, crate::machining2d::GenError> {
    let kind = if is_contour { "Rotary Contour" } else { "Rotary Parallel" };
    match tool.kind {
        ToolKind::BallNose => Ok(None),
        ToolKind::EndMill | ToolKind::BullNose if !is_contour => crate::multiaxis::ShapedCutter::of(kind, tool).map(Some),
        _ if is_contour => Err(crate::machining2d::GenError::Invalid(format!("{kind} needs a ball-nose tool, '{tool_name}' is a {}", tool.kind))),
        _ => Err(crate::machining2d::GenError::Invalid(format!(
            "{kind} needs a ball-nose, flat end mill or bull-nose tool, '{tool_name}' is a {}",
            tool.kind
        ))),
    }
}

/// Rotary Flow (#7523, the rotary half's second slice): the ball, and a
/// flat end mill or a bull nose seated on the ball's flow passes along
/// each pose (`multiaxis::rotary_flow_shaped`).
pub const ROTARY_FLOW: &[ToolKind] = ROTARY_PARALLEL;

/// The generator door of Rotary Flow (#7523): None for a ball (the kind
/// as it was), the cutter for a flat end mill or a bull nose, and a
/// refusal by name for anything else.
pub(super) fn rotary_flow_cutter(tool: &crate::tools::Tool, tool_name: &str) -> Result<Option<crate::multiaxis::ShapedCutter>, crate::machining2d::GenError> {
    match tool.kind {
        ToolKind::BallNose => Ok(None),
        ToolKind::EndMill | ToolKind::BullNose => crate::multiaxis::ShapedCutter::of("Rotary Flow", tool).map(Some),
        _ => Err(crate::machining2d::GenError::Invalid(format!("Rotary Flow needs a ball-nose, flat end mill or bull-nose tool, '{tool_name}' is a {}", tool.kind))),
    }
}

#[path = "tool_law_shaped.rs"]
mod shaped;
pub(super) use shaped::{flow_options, shaped_options};

/// Rotary Guided (#7523, the rotary half's third slice): the ball, and a
/// flat end mill or a bull nose seated on the ball's passes by slice 1's
/// drop along the radial (`multiaxis::rotary_guided_shaped`). The options
/// that slice does not prove for them refuse by name at the generator.
/// #8210: the bull nose is offered again now that the verifier reads its
/// corner on a turning pass (#8190); one whose flute ends inside its
/// corner is still refused by name (`guided_cutter`).
pub const ROTARY_GUIDED: &[ToolKind] = &[ToolKind::BallNose, ToolKind::EndMill, ToolKind::BullNose];

#[path = "tool_law_guided.rs"]
mod guided;
pub(super) use guided::{guided_cutter, guided_options};

/// 3D Finish (#1531): the ball in every pattern, and a flat end mill or a
/// bull-nose in the Waterline pattern only (`finish3d_tool` says which
/// pattern, by name). The ball stays first: it is the kind a refusal
/// suggests from the catalog.
pub const FINISH_3D: &[ToolKind] = &[ToolKind::BallNose, ToolKind::EndMill, ToolKind::BullNose];

/// Lathe nose kinds (Facing, Profile Rough/Finish, Chamfering, Taper and
/// Multi-Pass Turning): the insert's nose circle is the cut.
pub const INSERT: &[ToolKind] = &[ToolKind::Turning];

/// Band kinds (Groove Rough/Finish, Parting): the blade's width is the
/// footprint.
pub const BLADE: &[ToolKind] = &[ToolKind::Groove];

/// Threading: the V-form insert, or a grooving blade for helical oil grooves (#5566).
pub const THREAD_INSERT: &[ToolKind] = &[ToolKind::Thread, ToolKind::Groove];

/// Form turning: the ground gauge.
pub const FORM: &[ToolKind] = &[ToolKind::Form];

/// Turned boring: the bar riding the hole's wall on its nose.
pub const BAR: &[ToolKind] = &[ToolKind::Bore];

impl KindInfo {
    /// Whether a tool of `kind` belongs to this operation kind's family
    /// (M10.1 A). The family match only - a `true` here is no promise the
    /// generator's shape door will pass the particular tool.
    #[must_use]
    pub fn accepts(&self, kind: ToolKind) -> bool {
        self.tool_kinds.contains(&kind)
    }

    /// Whether this kind cuts with a tool from the library at all. A
    /// wire EDM kind does not (#532, [`NO_TOOL`]): its operation names
    /// no tool, and every tool door reads this word first.
    #[must_use]
    pub fn mounts_tool(&self) -> bool {
        !self.tool_kinds.is_empty()
    }
}

/// The touch probe (#108): the Probe operation mounts nothing else, and
/// no cutting kind mounts a probe.
pub const PROBE: &[ToolKind] = &[ToolKind::Probe];

/// The plasma torch (#670): the plasma operations mount nothing else,
/// and no cutting kind mounts a torch.
pub const TORCH: &[ToolKind] = &[ToolKind::Torch];

/// The waterjet nozzle (#1883): the waterjet operations mount nothing
/// else, and no cutting kind mounts a nozzle.
pub const NOZZLE: &[ToolKind] = &[ToolKind::Waterjet];

/// The laser head (#4081): the laser operations mount nothing else,
/// and no cutting kind mounts a laser head.
pub const LASER: &[ToolKind] = &[ToolKind::Laser];

/// No library tool (#532): a wire EDM kind mounts none - the wire's
/// diameter and spark gap are the machine's condition (#531), and a
/// tool beside it would be a second source for the same number. The
/// one empty set; [`KindInfo::mounts_tool`] is how the doors ask.
pub const NO_TOOL: &[ToolKind] = &[];

/// The radius a mill tool removes with certainty (#266): half its
/// diameter, except a Tap-kind tool (tap or thread mill), whose sure
/// removal is its thread's MINOR cylinder, `d / 2 - THREAD_DEPTH_PER_PITCH
/// x pitch` (ISO 724, the depth `machining2d::thread_mill` reads). CAD
/// models a tapped hole at that minor size and the thread band outside
/// it is meant to be cut, so judging a tap at its full diameter called
/// every such hole a gouge. Into solid metal the core still gouges.
/// The program sim sweeps this radius (`stock_sim::plan_program`), and
/// the generator's verify re-reads a Z tap cycle's `Gouge` convictions
/// at it (`tap_core`); its rapids keep the full diameter. A pitch too
/// coarse to leave a core is refused by name.
pub fn cutting_radius(tool: &crate::tools::Tool) -> Result<f64, String> {
    let radius = tool.diameter * 0.5;
    // A thread mill sweeps its tooth roots the same way (#894): the
    // teeth cut only the thread band, at its coarsest pitch.
    if !matches!(tool.kind, ToolKind::Tap | ToolKind::ThreadMill | ToolKind::ThreadMillSingle) {
        return Ok(radius);
    }
    // #987: a thread mill's teeth stand the internal depth of its own
    // form high; a tap keeps the ISO reading (no other tap form is cut).
    let form = if tool.kind == ToolKind::Tap { crate::machining2d::ThreadForm::Iso60 } else { tool.thread_form };
    let core = radius - form.depth(tool.pitch, false);
    if !(core.is_finite() && core > 0.0) {
        return Err(format!("{} leaves no thread core (diameter {}, pitch {})", tool.kind, tool.diameter, tool.pitch));
    }
    Ok(core)
}

/// The sinker electrode (#541): the sinker operations mount nothing
/// else, and no cutting kind mounts an electrode.
pub const ELECTRODE: &[ToolKind] = &[ToolKind::Electrode];

/// The undercut cutters (#1444): a head wider than its neck cuts
/// sideways only, so only the Slot Undercut kind mounts them, and it
/// mounts nothing else - an end mill has no overhang to cut a roof with.
pub const UNDERCUT: &[ToolKind] = &[ToolKind::TSlot, ToolKind::Keyseat, ToolKind::Dovetail, ToolKind::Lollipop];

/// The wire EDM wire (#2011): the wire operations mount nothing else,
/// and no cutting kind mounts a wire.
pub const WIRE: &[ToolKind] = &[ToolKind::Wire];

#[cfg(test)]
mod rotary_twin_tests {
    use super::*;

    fn tool(name: &str) -> crate::tools::Tool {
        crate::tools::catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog")
    }

    /// #7523: the ball keeps both twins as they were; Rotary Parallel seats
    /// a flat end mill or a bull nose; Rotary Contour keeps its ball door.
    #[test]
    fn rotary_parallel_opens_to_a_flat_tool_and_rotary_contour_does_not() {
        assert_eq!(rotary_twin_cutter(false, &tool("BN-0600"), "b").ok(), Some(None));
        assert_eq!(rotary_twin_cutter(true, &tool("BN-0600"), "b").ok(), Some(None));
        for name in ["EM-0600-4FL", "BB-0600-R1"] {
            assert!(rotary_twin_cutter(false, &tool(name), name).is_ok_and(|c| c.is_some()), "{name}");
            let e = rotary_twin_cutter(true, &tool(name), name).expect_err(name);
            assert!(e.to_string().contains("Rotary Contour needs a ball-nose tool"), "{e}");
        }
        let mut drill = tool("EM-0600-4FL");
        drill.kind = ToolKind::Drill;
        let e = rotary_twin_cutter(false, &drill, "d").expect_err("a drill");
        assert!(e.to_string().contains("Rotary Parallel needs a ball-nose, flat end mill or bull-nose tool"), "{e}");
    }

    /// #7523 slice 2: Rotary Flow keeps the ball as it was and seats a flat
    /// end mill or a bull nose; any other cutter is refused by name.
    #[test]
    fn rotary_flow_opens_to_a_flat_tool_and_a_bull_nose() {
        assert_eq!(rotary_flow_cutter(&tool("BN-0600"), "b").ok(), Some(None));
        for name in ["EM-0600-4FL", "BB-0600-R1"] {
            assert!(rotary_flow_cutter(&tool(name), name).is_ok_and(|c| c.is_some()), "{name}");
        }
        let mut drill = tool("EM-0600-4FL");
        drill.kind = ToolKind::Drill;
        let e = rotary_flow_cutter(&drill, "d").expect_err("a drill");
        assert!(e.to_string().contains("Rotary Flow needs a ball-nose, flat end mill or bull-nose tool"), "{e}");
    }
}
