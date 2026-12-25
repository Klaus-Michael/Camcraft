//! #897: the refusal table of the hole cycles - each hole tool kind with
//! each cycle, on a Z hole and on a cross hole. A cell says the cycle that
//! runs and where its tip stops, or the rule that refuses it. A change of
//! one rule in `cycle.rs`, `cross.rs`, `spot_cone.rs`, `spot_to.rs` or
//! `pilot.rs` changes a cell by name. The cells are literals. One script run
//! read the same cells on `main` at c556bd48c (before this PR): the 154 that
//! it has are equal.
//!
//! Provenance: our own kernel's rules; the numbers are the cone's and the
//! hole's plane geometry.

use super::tests::drill_tool;
use super::*;
use crate::cl::CycleKind;
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::machining2d::GenError;
use crate::tools::{Tool, ToolKind};

/// Every cycle, in the column order of the tables.
const CYCLES: [CycleChoice; 13] = [
    CycleChoice::Auto,
    CycleChoice::Spot,
    CycleChoice::SpotTo { mouth_um: 5000 },
    CycleChoice::Drill,
    CycleChoice::Peck,
    CycleChoice::Deep,
    CycleChoice::Tap,
    CycleChoice::FloatingTap,
    CycleChoice::Bore,
    CycleChoice::BackBore,
    CycleChoice::Ream,
    CycleChoice::FineBore { shift_x_um: 100, shift_y_um: 0 },
    CycleChoice::ChipBreakTap,
];

/// The column of a cycle. A new cycle does not compile until it has one.
fn column(c: CycleChoice) -> usize {
    match c {
        CycleChoice::Auto => 0,
        CycleChoice::Spot => 1,
        CycleChoice::SpotTo { .. } => 2,
        CycleChoice::Drill => 3,
        CycleChoice::Peck => 4,
        CycleChoice::Deep => 5,
        CycleChoice::Tap => 6,
        CycleChoice::FloatingTap => 7,
        CycleChoice::Bore => 8,
        CycleChoice::BackBore => 9,
        CycleChoice::Ream => 10,
        CycleChoice::FineBore { .. } => 11,
        CycleChoice::ChipBreakTap => 12,
    }
}

/// The words of each refusal, and its short name in the tables.
const RULES: [(&str, &str); 11] = [
    ("a center drill is not cut yet", "center"),
    ("a tap only taps", "tap-only"),
    ("a spot drill only spots", "spot-only"),
    ("a chamfer mill only spots", "cone-only"),
    ("does not spot to a diameter", "no-mouth"),
    ("remove the stated bottom", "two-depths"),
    ("plunges into solid", "solid"),
    ("are not this cycle's word", "not-radial"),
    ("is not radial-capable", "not-radial"),
    ("is not cut on a cross hole yet", "cross-pilot"),
    // #3482: the tables state no peck, and a chip-break tap has no Auto one.
    ("state the peck depth", "no-peck"),
];

fn rule(e: &GenError) -> String {
    let said = e.to_string();
    RULES.iter().find(|(words, _)| said.contains(words)).map_or(said.clone(), |(_, name)| (*name).to_string())
}

/// A 6 mm tool of `kind`. The pitch lets the tap cycles reach the hole
/// rules; the 5 mm shank leaves room for the fine-bore shift.
fn tool(kind: ToolKind) -> Tool {
    let opens = matches!(kind, ToolKind::Tap | ToolKind::Bore | ToolKind::Reamer);
    let base = Tool { kind, pitch: 1.0, shank_d: 5.0, center_cutting: !opens, ..drill_tool(6.0) };
    match kind {
        ToolKind::SpotDrill | ToolKind::Taper => Tool { tip_angle: 90.0, ..base },
        ToolKind::CenterDrill => Tool { tip_angle: 60.0, tip_diameter: 2.0, width: 3.0, ..base },
        _ => base,
    }
}

fn piloted() -> Tool {
    Tool { tip_angle: 0.0, tip_diameter: 3.0, width: 2.0, ..tool(ToolKind::Counterbore) }
}

/// The D6 hole from Z 10 to Z 2.
fn hole() -> [Hole; 1] {
    [Hole { xy: Point2::new(0.0, 0.0), radius: 3.0, entry_z: 10.0, floor_z: 2.0, through: false, stepped: false }]
}

fn z_params<'a>(tool: &'a Tool, holes: &'a [Hole], cycle: CycleChoice, bottom_z: Option<f64>) -> CycleParams<'a> {
    CycleParams {
        material_top: &[],
        through_clear: THROUGH_CLEAR,
        break_through_from: BreakThroughFrom::default(),
        clearance_z: 20.0,
        r_z: 11.0,
        hop_z: None,
        bottom_z,
        cycle,
        peck: 0.0,
        dwell: 0.0,
        feed: 300.0,
        plunge_feed: 100.0,
        tool,
        holes, deep: None,
    }
}

fn on_z(tool: &Tool, cycle: CycleChoice, bottom_z: Option<f64>) -> String {
    match drill(&z_params(tool, &hole(), cycle, bottom_z)) {
        Ok(t) => {
            assert_eq!(t.cycles.len(), 1, "{cycle:?}");
            let c = &t.cycles[0];
            // One rule: the kernel runs a Spot cycle where `spots` says so,
            // and the tip of the moves is the tip of the record.
            assert_eq!(c.kind == CycleKind::Spot, spots(cycle, tool.kind), "{:?} {cycle:?}", tool.kind);
            let low = t.moves.iter().map(|m| m.to.z).fold(f64::INFINITY, f64::min);
            assert!((low - c.bottom_z).abs() < 1e-9, "{cycle:?}: {low}");
            format!("{:?} {}", c.kind, (c.bottom_z * 1000.0).round() / 1000.0)
        }
        Err(e) => rule(&e),
    }
}

/// The same hole on a D30 bar, from X 15 to X 7: the depth of the cut.
fn on_cross(tool: &Tool, cycle: CycleChoice) -> String {
    let holes = [CrossHole {
        origin: Point3::new(15.0, 0.0, 10.0),
        dir: Point3::new(-1.0, 0.0, 0.0),
        radius: 3.0,
        entry_d: 0.0,
        floor_d: -8.0,
        through: false,
    }];
    let p = CrossParams {
        clearance_d: 2.0,
        r_d: 1.0,
        hop_d: None,
        bottom_d: None,
        cycle,
        peck: 0.0,
        dwell: 0.0,
        feed: 500.0,
        plunge_feed: 100.0,
        stock_r: 15.0,
        stock_z_max: None,
        tool,
        holes: &holes,
        through_clear: THROUGH_CLEAR,
        break_through_from: BreakThroughFrom::default(),
    };
    match cross_drill(&p) {
        Ok(t) => format!("cut {}", 15.0 - t.moves.iter().map(|m| m.to.x).fold(f64::INFINITY, f64::min)),
        Err(e) => rule(&e),
    }
}

/// `want` reads as one word for each column, split at `|`.
fn check(name: &str, want: &str, got: impl Fn(CycleChoice) -> String) {
    let want: Vec<&str> = want.split('|').map(str::trim).collect();
    assert_eq!(want.len(), CYCLES.len(), "{name}: one cell for each cycle");
    for c in CYCLES {
        assert_eq!(got(c), want[column(c)], "{name} on {c:?}");
    }
}

#[test]
fn each_hole_tool_and_cycle_runs_or_is_refused_by_its_own_rule_on_a_z_hole() {
    use ToolKind as K;
    //          Auto | Spot | Spot to 5 | Drill | Peck | Deep | Tap | FloatingTap | Bore | BackBore | Ream | FineBore | ChipBreakTap
    let opened = "Tap 2 | FloatingTap 2 | Bore 2 | BackBore 2 | Ream 2 | FineBore 2 | no-peck";
    let rows = [
        (K::Drill, format!("Peck 2 | Spot 8 | Spot 8.498 | Drill 2 | Peck 2 | Deep 2 | {opened}")),
        (K::Tap, "Tap 2 | tap-only | no-mouth | tap-only | tap-only | tap-only | Tap 2 | FloatingTap 2 | tap-only | tap-only | tap-only | tap-only | no-peck".to_string()),
        (K::Bore, format!("Bore 2 | solid | no-mouth | solid | solid | solid | {opened}")),
        (K::Reamer, format!("Ream 2 | solid | no-mouth | solid | solid | solid | {opened}")),
        (K::Counterbore, format!("Drill 2 | Spot 8 | no-mouth | Drill 2 | Peck 2 | Deep 2 | {opened}")),
        (K::SpotDrill, format!("spot-only | Spot 8 | Spot 7.5 {}", "| spot-only ".repeat(10))),
        (K::CenterDrill, format!("center {}", "| center ".repeat(12))),
        (K::Taper, format!("Spot 8 | Spot 8 | no-mouth {}", "| cone-only ".repeat(10))),
    ];
    for (kind, want) in rows {
        // No counterbore has a pilot or a lead here: a plain flat face.
        let t = if kind == K::Counterbore { Tool { tip_angle: 0.0, ..tool(kind) } } else { tool(kind) };
        check(&format!("{kind}"), &want, |c| on_z(&t, c, None));
    }
}

/// #4990 opened the cycles to a piloted counterbore: its face stops at the
/// stated Z 6 and its tip 2 mm deeper. No refusal of #897 closes them again.
#[test]
fn a_piloted_counterbore_keeps_its_cycles() {
    let want = "Drill 4 | Spot 4 | two-depths | Drill 4 | Peck 4 | Deep 4 | Tap 4 | FloatingTap 4 | Bore 4 | BackBore 4 | Ream 4 | FineBore 4 | no-peck";
    check("piloted counterbore", want, |c| on_z(&piloted(), c, Some(6.0)));
}

#[test]
fn each_hole_tool_and_cycle_runs_or_is_refused_by_its_own_rule_on_a_cross_hole() {
    use ToolKind as K;
    let closed = "| not-radial ".repeat(7);
    let cell = |auto: &str, spot: &str, deep: &str| format!("{auto} | {spot} | not-radial | {deep} | {deep} | {deep} {closed}");
    for (kind, want) in [
        (K::Drill, cell("cut 8", "cut 2", "cut 8")),
        (K::Tap, cell("not-radial", "tap-only", "tap-only")),
        (K::Bore, cell("not-radial", "solid", "solid")),
        (K::Reamer, cell("not-radial", "solid", "solid")),
        (K::Counterbore, cell("cut 8", "cut 2", "cut 8")),
        (K::SpotDrill, cell("spot-only", "cut 2", "spot-only")),
        (K::CenterDrill, cell("center", "center", "center")),
        (K::Taper, cell("cut 2", "cut 2", "cone-only")),
    ] {
        check(&format!("cross {kind}"), &want, |c| on_cross(&tool(kind), c));
    }
    check("cross piloted counterbore", &cell("cross-pilot", "cross-pilot", "cross-pilot"), |c| on_cross(&piloted(), c));
}

/// The one predicate that the kernels, the break-through note and the Drill
/// page read: both spot choices for every tool, Auto for a chamfer mill only.
#[test]
fn one_predicate_says_which_cycles_spot() {
    for kind in [ToolKind::Drill, ToolKind::Counterbore, ToolKind::SpotDrill, ToolKind::CenterDrill, ToolKind::Taper] {
        for c in CYCLES {
            let want = match c {
                CycleChoice::Spot | CycleChoice::SpotTo { .. } => true,
                CycleChoice::Auto => kind == ToolKind::Taper,
                _ => false,
            };
            assert_eq!(spots(c, kind), want, "{kind} {c:?}");
        }
    }
}

#[test]
fn a_spot_wider_than_the_tool_is_refused_for_each_tool_that_reads_a_mouth() {
    for kind in [ToolKind::Drill, ToolKind::SpotDrill, ToolKind::CenterDrill, ToolKind::Taper] {
        let why = on_z(&tool(kind), CycleChoice::SpotTo { mouth_um: 6001 }, None);
        assert!(why.contains("is wider than the 6 mm"), "{kind}: {why}");
    }
}

#[test]
fn a_point_angle_out_of_range_never_spots() {
    for angle in [0.0, -90.0, 180.0, 200.0, 360.0, f64::NAN, f64::INFINITY] {
        for kind in [ToolKind::SpotDrill, ToolKind::Taper] {
            let t = Tool { tip_angle: angle, ..tool(kind) };
            let (z, cross) = (on_z(&t, CycleChoice::Spot, None), on_cross(&t, CycleChoice::Spot));
            assert!(z.contains("cannot spot the hole at (0, 0)"), "{kind} {angle}: {z}");
            assert!(cross.contains("cannot spot the hole at"), "{kind} {angle}: {cross}");
            let to = on_z(&t, CycleChoice::SpotTo { mouth_um: 4000 }, None);
            assert!(!to.starts_with("Spot"), "{kind} {angle}: {to}");
        }
    }
}

/// A chamfer mill that spots stays inside its cone, on Spot and on Auto: the
/// D6 head's 90 degree cone is 3 mm long.
#[test]
fn a_chamfer_mill_spots_no_deeper_than_its_cone() {
    let head = tool(ToolKind::Taper);
    for c in [CycleChoice::Spot, CycleChoice::Auto] {
        assert_eq!(on_z(&head, c, Some(7.0)), "Spot 7", "{c:?}");
        let deep = on_z(&head, c, Some(6.9));
        assert!(deep.contains("its full diameter would plunge"), "{c:?}: {deep}");
    }
}

/// A center drill is refused at each depth: inside its pilot, past its cone
/// and past its flutes, where its body would enter the hole.
#[test]
fn a_center_drill_is_refused_at_each_depth() {
    let short = Tool { flute_len: 5.0, ..tool(ToolKind::CenterDrill) };
    for bottom in [9.0, 6.0, 2.0, -40.0] {
        for c in [CycleChoice::Auto, CycleChoice::Spot, CycleChoice::Drill] {
            assert_eq!(on_z(&short, c, Some(bottom)), "center", "{c:?} to {bottom}");
        }
    }
    let past = on_z(&short, CycleChoice::SpotTo { mouth_um: 6000 }, None);
    assert!(past.contains("more than the 5 mm flute length"), "{past}");
}
