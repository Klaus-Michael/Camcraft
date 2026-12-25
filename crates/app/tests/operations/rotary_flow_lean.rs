//! #7342: Rotary Flow states a lean (tool lead/lag) OR a lateral shift,
//! never both. A project that states both - an old file - is refused at
//! generate by name, never summed. On a machine with one rotary (the
//! microARC 4's A about X) the lead turns the tool about A, and the
//! machine check the post runs finds every pose reachable; a lag is
//! refused at generate by name, never posted as moves the 4-axis post
//! rejects one by one. A shift alone generates there. A mill-turn whose
//! one rotary is the spindle's C refuses any lean by name at the gate.
//!
//! Part of the `operations` suite. Gate map: covers app::operation (the RotaryFlow arm's lean gate,
//! `rotary_flow_lean`), the project file reader.
//!
//! Provenance: our own fixtures over our own machine files; no vendor
//! material.

use flecs_ecs::prelude::World;

use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, LoadMachine, SetStock};
use camcraft_app::geometry::{feature, Mesh, Point3, Triangle};
use camcraft_app::model;
use camcraft_app::operation::{FeatureSel, GeoSel, Height, OpParams, OpStatus, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;

/// An A about X, stated `[1, 0, 0]`: one rotary.
const MICROARC: &str = "Tormach 770MX + microARC 4";
/// A head A about X and B about Y: two rotaries.
const TRUNNION: &str = "Tilt-head 5-axis";

/// `rotary_flow_band.rs`'s turned bar laid along world X: wall r6 with
/// the shoulder r6 to r5 between x = 2 and x = 8, neck r5; 72 facets
/// around, capped.
fn bar(along_z: bool) -> Vec<Triangle> {
    let pt = |rho: f64, s: f64, j: usize| {
        let th = std::f64::consts::TAU * j as f64 / 72.0;
        let (c, d) = (rho * th.cos(), rho * th.sin());
        if along_z { Point3::new(c, d, s) } else { Point3::new(s, c, d) }
    };
    let meridian = [(0.0, -16.0), (6.0, -16.0), (6.0, -8.0), (6.0, 2.0), (5.0, 8.0), (5.0, 16.0), (0.0, 16.0)];
    let mut f = Vec::new();
    for w in meridian.windows(2) {
        let ((ra, za), (rb, zb)) = (w[0], w[1]);
        for j in 0..72 {
            let k = (j + 1) % 72;
            let (a1, a2, b1, b2) = (pt(ra, za, j), pt(ra, za, k), pt(rb, zb, j), pt(rb, zb, k));
            if ra <= 1e-12 {
                f.push(Triangle::new(a1, b2, b1));
            } else if rb <= 1e-12 {
                f.push(Triangle::new(a1, a2, b2));
            } else {
                f.push(Triangle::new(a1, a2, b2));
                f.push(Triangle::new(a1, b2, b1));
            }
        }
    }
    f
}

fn flow(lead: f64, lag: f64, shift: f64) -> OpParams {
    OpParams::RotaryFlow {
        tolerance: 0.1,
        stepover: Some(2.0),
        clearance_z: Height::fixed(25.0),
        retract_z: None,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        link_style: camcraft_app::multiaxis::RotaryLinkStyle::Lift,
        lateral_shift: shift,
        stock_to_leave: 0.0,
        lead_deg: lead,
        lag_deg: lag,
        max_tilt_deg: 60.0,
        pass_lead: camcraft_app::multiaxis::RotaryLead::None,
        stated_axis: Some([1.0, 0.0, 0.0]),
        stepdown: None,
        max_passes: None,
    }
}

/// The ring chains at x = 2 and x = 8 (the shoulder): the band's two sides.
fn band_picks(world: &World, axial: usize) -> SrcRef {
    let e = model::find_by_name(world, "bar").expect("bar");
    let f = model::features_of(world, &e).expect("features");
    let mut items: Vec<(f64, GeoSel)> = feature::chains(&f)
        .into_iter()
        .filter_map(|c| {
            let pts = feature::chain_points(&f, &c);
            let at = [2.0, 8.0].into_iter().find(|&st| pts.len() >= 10 && pts.iter().all(|p| (p[axial] - st).abs() < 1e-4));
            at.map(|st| (st, GeoSel { entity: "bar".into(), feature: FeatureSel::Chain(c.id) }))
        })
        .collect();
    items.sort_by(|a, b| a.0.total_cmp(&b.0));
    assert_eq!(items.len(), 2, "the band's two ring chains");
    SrcRef::Selection(items.into_iter().map(|(_, g)| g).collect())
}

fn build(params: OpParams, machine: Option<&str>) -> World {
    build_on(params, machine, false)
}

/// [`build`] with the bar along world X, or along Z (a mill-turn's
/// spindle line, its stated axis then `[0, 0, 1]`).
fn build_on(mut params: OpParams, machine: Option<&str>, along_z: bool) -> World {
    if let (true, OpParams::RotaryFlow { stated_axis, .. }) = (along_z, &mut params) {
        *stated_axis = Some([0.0, 0.0, 1.0]);
    }
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    let tool = catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("catalog ball");
    h.execute(&world, AddTool::new(&world, "BN-0600", tool).expect("tool"));
    if let Some(m) = machine {
        h.execute(&world, LoadMachine::builtin(&world, m).expect("machine"));
    }
    let loc = if along_z {
        Location { pos: Point3::new(0.0, 0.0, -16.0), ..Location::default() }
    } else {
        Location {
            pos: Point3::new(-16.0, 0.0, 0.0),
            rot: camcraft_app::geometry::quat_from_axis_angle(1, std::f64::consts::FRAC_PI_2),
        }
    };
    h.execute(&world, SetStock::new(&world, StockShape::Cylinder { diameter: 12.0, height: 32.0 }, loc).expect("stock"));
    h.execute(&world, ImportModel::from_mesh("bar", Mesh::from_facets(bar(along_z))));
    h.execute(&world, CreateOperation::new(&world, "OP", "BN-0600", band_picks(&world, if along_z { 2 } else { 0 }), params).expect("create"));
    world
}

/// The generation's refusal text, or "generated" when it ran (and left
/// the op Ok).
fn generate(world: &World) -> String {
    match GenerateOperation::new(world, "OP") {
        Err(e) => e.to_string(),
        Ok(cmd) => {
            History::default().execute(world, cmd);
            let e = model::find_by_name(world, "OP").expect("op");
            match camcraft_app::operation::status_of(world, &e) {
                OpStatus::Ok => "generated".into(),
                other => format!("{other:?}"),
            }
        }
    }
}

#[test]
fn a_project_with_lead_and_shift_both_set_is_refused_by_name() {
    // An old project states both: the file reads (the two stay
    // editable on the page), and generate refuses - on any machine.
    for machine in [None, Some(TRUNNION), Some(MICROARC)] {
        for (lead, lag) in [(10.0, 0.0), (0.0, 5.0)] {
            let world = build(flow(lead, lag, 1.0), machine);
            let got = generate(&world);
            assert!(got.contains("lead/side tilt and shift both set; pick one"), "{machine:?} lead {lead} lag {lag}: {got}");
        }
    }
}

/// The machine check the post runs before it writes (the limit clause
/// of the post gate): its problems, empty when every move is reachable.
fn machine_problems(world: &World) -> Vec<String> {
    camcraft_app::posting::machine_checks(world)
        .into_iter()
        .flat_map(|(_, c)| match c {
            Ok(c) => c.problems,
            Err(e) => vec![e],
        })
        .collect()
}

#[test]
fn a_one_rotary_machine_turns_the_lead_about_a_and_refuses_a_lag() {
    for lead in [10.0, 20.0, -10.0] {
        let world = build(flow(lead, 0.0, 0.0), Some(MICROARC));
        assert_eq!(generate(&world), "generated", "lead {lead} on the microARC 4");
        let poses = super_moves(&world);
        assert!(poses.iter().all(|a| a[0].abs() < 1e-9), "lead {lead}: a pose tilts toward X");
        let p = machine_problems(&world);
        assert!(p.is_empty(), "lead {lead}: the post's machine check refuses: {p:?}");
    }
    for (lead, lag) in [(0.0, 10.0), (5.0, 3.0)] {
        let got = generate(&build(flow(lead, lag, 0.0), Some(MICROARC)));
        assert!(
            got.contains("Tormach 770MX + microARC 4 has one rotary (A)") && got.contains("side tilt angle of") && got.contains("no turn about the rotary reaches that pose"),
            "lead {lead} lag {lag}: {got}"
        );
    }
    for shift in [0.0, 1.0] {
        let world = build(flow(0.0, 0.0, shift), Some(MICROARC));
        assert_eq!(generate(&world), "generated", "shift {shift}");
        assert!(machine_problems(&world).is_empty(), "shift {shift}");
    }
}

/// Every move's stated pose.
fn super_moves(world: &World) -> Vec<[f64; 3]> {
    let e = model::find_by_name(world, "OP").expect("op");
    let tp = model::toolpath_of(world, &e).expect("a cached path");
    tp.path.moves.iter().map(|m| m.axis.expect("a stated pose")).collect()
}

#[test]
fn a_two_rotary_machine_keeps_the_lean() {
    // The gate hands a 5-axis lean to the kernel, and the tool takes the
    // leaned pose in the air: before #7342 even a 3 deg lead was refused
    // here at move 3, the whole lean turned inside the first cut chord.
    for (lead, lag) in [(3.0, 0.0), (10.0, 0.0), (20.0, 0.0), (0.0, 5.0)] {
        assert_eq!(generate(&build(flow(lead, lag, 0.0), Some(TRUNNION))), "generated", "lead {lead} lag {lag}");
    }
    assert_eq!(generate(&build(flow(0.0, 0.0, 1.0), Some(TRUNNION))), "generated", "a shift alone");
}

#[test]
fn a_spindle_c_mill_turn_refuses_a_lean_by_name_before_planning() {
    // The built-in Mill-turn's one rotary is the spindle's C: its C
    // stamp holds the live tool on its radial station, so a lead or a lag is refused at the gate by
    // name - not after the whole path is planned, with a move number.
    for (lead, lag) in [(10.0, 0.0), (0.0, 4.0)] {
        let got = generate(&build_on(flow(lead, lag, 0.0), Some("Mill-turn"), true));
        assert!(got.contains("'s one rotary is the spindle's C, which turns the part; its C stamp holds the live tool on its radial station") && !got.contains("move "), "lead {lead} lag {lag}: {got}");
    }
    assert_eq!(generate(&build_on(flow(0.0, 0.0, 0.0), Some("Mill-turn"), true)), "generated", "no lean on the C spindle");
}
