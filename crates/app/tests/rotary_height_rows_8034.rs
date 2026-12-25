//! #8034: what the three Z-plane rotary kinds do with Clearance Z, Top Z
//! and Bottom Z while the matching radius is on. The Heights tab hides a Z
//! row only where this generator ignores it, so each row is measured here:
//! the same op is generated twice with only that Z changed, once with the
//! radius off (the Z must matter: the probe is not vacuous) and once with
//! the radius on (the Z must not matter, or the page may not hide it).
//!
//! Provenance: our own fixtures (the rotary suite's turned bar); the law is
//! the Prime Directive's "the page says what the program does".
//!
//! Gate map (M4.4): covers app::operation, motion::multiaxis, ui::egui_app.

use flecs_ecs::prelude::World;

use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::{quat_from_axis_angle, Mesh, Point3, Triangle};
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, RadialHeight, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;

/// The turned bar's meridian (rho, z): wall r6, shoulder, neck r5.
const MERIDIAN: [(f64, f64); 6] = [(0.0, -16.0), (6.0, -16.0), (6.0, -2.0), (5.0, 2.0), (5.0, 16.0), (0.0, 16.0)];

#[derive(Clone, Copy, Debug)]
enum Kind {
    Contour,
    Parallel,
    Offset,
}

/// Which row of the tab a probe changes.
#[derive(Clone, Copy, Debug)]
enum Row {
    Clearance,
    Top,
    Bottom,
}

fn bar(laid: bool) -> Vec<Triangle> {
    let n = 16;
    let pt = |rho: f64, z: f64, j: usize| {
        let th = std::f64::consts::TAU * j as f64 / n as f64;
        if laid { Point3::new(z, rho * th.cos(), rho * th.sin()) } else { Point3::new(rho * th.cos(), rho * th.sin(), z) }
    };
    let mut f = Vec::new();
    for w in MERIDIAN.windows(2) {
        let ((ra, za), (rb, zb)) = (w[0], w[1]);
        for j in 0..n {
            let k = (j + 1) % n;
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

/// The op's params: every Z a fixed number, `z` the one under test, the
/// radii of `radii` on.
fn params(kind: Kind, row: Row, z: f64, radii: &[Row]) -> OpParams {
    let on = |r: Row, v: f64| radii.iter().any(|x| std::mem::discriminant(x) == std::mem::discriminant(&r)).then(|| RadialHeight::absolute(v));
    let pick = |r: Row, base: f64| Height::fixed(if std::mem::discriminant(&r) == std::mem::discriminant(&row) { z } else { base });
    let (clearance_z, top_z, bottom_z) = (pick(Row::Clearance, 25.0), pick(Row::Top, 12.0), pick(Row::Bottom, -12.0));
    let (clearance_r, top_r, bottom_r) = (on(Row::Clearance, 16.2), on(Row::Top, if matches!(kind, Kind::Contour) { 6.5 } else { 5.9 }), on(Row::Bottom, 5.2));
    match kind {
        Kind::Contour => OpParams::RotaryContour {
            tolerance: 0.1,
            chord_tolerance: None,
            clearance_z,
            retract_z: None,
            top_z,
            bottom_z,
            clearance_r,
            retract_r: None,
            top_r,
            bottom_r,
            feed: 500.0,
            plunge_feed: 100.0,
            climb: true,
            lead_deg: 0.0,
            lag_deg: 0.0,
            max_tilt_deg: 60.0,
            stated_axis: None,
            picks: Default::default(),
            pass_lead: Default::default(),
        },
        Kind::Parallel => OpParams::RotaryParallel {
            tolerance: 0.1,
            chord_tolerance: None,
            stepover: Some(2.0),
            clearance_z,
            retract_z: None,
            top_z,
            bottom_z,
            clearance_r,
            retract_r: None,
            top_r,
            bottom_r,
            feed: 500.0,
            plunge_feed: 100.0,
            climb: true,
            lead_deg: 0.0,
            lag_deg: 0.0,
            max_tilt_deg: 60.0,
            stated_axis: None,
            picks: Default::default(),
            pass_lead: Default::default(),
            stepdown: None,
            max_passes: None,
            stock_to_leave: 0.0,
        },
        Kind::Offset => OpParams::RotaryOffset {
            links: camcraft_app::links::Links::ROUGH3D,
            tolerance: 0.1,
            stepover: 3.5,
            stock_to_leave: 0.5,
            clearance_z,
            top_z,
            bottom_z,
            clearance_r,
            top_r,
            stepdown: 0.5,
            feed: 500.0,
            plunge_feed: 100.0,
            climb: true,
            strategy: camcraft_app::machining2d::PocketStrategy::Auto,
            entry: camcraft_app::machining3d::Entry3D::Plunge,
            helix_radius: 1.0,
            optimal_load: camcraft_app::load::DEFAULT_OPTIMAL_LOAD,
            lead_deg: 0.0,
            lag_deg: 0.0,
            max_tilt_deg: 60.0,
            stated_axis: None,
            picks: Default::default(),
        },
    }
}

/// The program as a string, or the refusal: two equal strings are two equal programs.
fn program(kind: Kind, laid: bool, row: Row, z: f64, radii: &[Row]) -> String {
    let world: World = camcraft_app::world::new_world();
    let mut h = History::default();
    let tool = catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("catalog ball");
    h.execute(&world, AddTool::new(&world, "BN-0600", tool).expect("tool"));
    let loc = if laid {
        Location { pos: Point3::new(-16.0, 0.0, 0.0), rot: quat_from_axis_angle(1, std::f64::consts::FRAC_PI_2) }
    } else {
        Location { pos: Point3::new(0.0, 0.0, -16.0), rot: quat_from_axis_angle(2, 0.0) }
    };
    h.execute(&world, SetStock::new(&world, StockShape::Cylinder { diameter: 12.4, height: 32.0 }, loc).expect("stock"));
    h.execute(&world, ImportModel::from_mesh("bar", Mesh::from_facets(bar(laid))));
    let op = CreateOperation::new(&world, "OP", "BN-0600", SrcRef::Entity("bar".into()), params(kind, row, z, radii));
    h.execute(&world, op.expect("create"));
    match GenerateOperation::new(&world, "OP") {
        Err(e) => format!("refused: {e:?}"),
        Ok(cmd) => {
            h.execute(&world, cmd);
            let e = model::find_by_name(&world, "OP").expect("op");
            match model::toolpath_of(&world, &e) {
                Some(t) => format!("{:?}", t.path.moves),
                None => format!("no path: {:?}", camcraft_app::operation::status_of(&world, &e)),
            }
        }
    }
}

/// What the Heights tab may say about Clearance Z beside a Clearance radius:
/// - a Clearance Z that CLEARS the work (25 against 40) changes nothing, on
///   every kind and both bar orientations;
/// - Rotary Offset reads Clearance Z in no case (3, -50 included): its row
///   hides;
/// - Rotary Contour on a laid bar reads only the radius, but Rotary Contour
///   on a standing bar and Rotary Parallel on a laid bar still hand the
///   planner the Z, so a value below the work (3) changes the program: those
///   kinds keep the row, with a note, and never hide a value the program reads;
/// - Top Z and Bottom Z are axial stations beside a Top or Bottom radius (a
///   band): the Z is still read there. A refusal counts as "read".
#[test]
fn clearance_z_beside_its_radius_is_read_only_below_the_work_and_never_by_offset() {
    let clear = &[Row::Clearance];
    for kind in [Kind::Contour, Kind::Parallel, Kind::Offset] {
        for laid in [false, true] {
            // Two equal refusals would read as two equal programs below.
            let control = program(kind, laid, Row::Clearance, 25.0, clear);
            if matches!(kind, Kind::Parallel) && !laid {
                // No program to compare: this pair is refused by name.
                assert!(control.contains("the work stands on its axis"), "Parallel standing: {control:.300}");
                continue;
            }
            assert!(control.starts_with('['), "{kind:?} laid={laid}: the control has a path: {control:.300}");
            let same = |row, a, b, radii: &[Row]| program(kind, laid, row, a, radii) == program(kind, laid, row, b, radii);
            assert!(same(Row::Clearance, 25.0, 40.0, clear), "{kind:?} laid={laid}: a Clearance Z that clears the work is not read");
        }
        let laid_same = |a, b| program(kind, true, Row::Clearance, a, clear) == program(kind, true, Row::Clearance, b, clear);
        let standing_same = |a, b| program(kind, false, Row::Clearance, a, clear) == program(kind, false, Row::Clearance, b, clear);
        match kind {
            Kind::Offset => {
                for z in [3.0, -50.0, 1e9] {
                    assert!(laid_same(25.0, z) && standing_same(25.0, z), "Offset never reads Clearance Z ({z})");
                }
            }
            Kind::Contour => {
                assert!(laid_same(25.0, 3.0) && laid_same(25.0, -50.0), "Contour laid reads only the radius");
                assert!(!standing_same(25.0, 3.0), "Contour standing: a Clearance Z below the work moves the program");
                assert!(!standing_same(25.0, -50.0), "Contour standing: so does one far below it");
            }
            Kind::Parallel => {
                assert!(!laid_same(25.0, 3.0), "Parallel laid: a Clearance Z below the work moves the program");
                assert!(!laid_same(25.0, -50.0), "Parallel laid: so does one far below it");
            }
        }
        if !matches!(kind, Kind::Offset) {
            assert!(program(kind, true, Row::Clearance, 25.0, &[]) != program(kind, true, Row::Clearance, 40.0, &[]), "{kind:?}: Clearance Z with no radius is read");
        }
        let same = |row, a, b, radii: &[Row]| program(kind, true, row, a, radii) == program(kind, true, row, b, radii);
        assert!(!same(Row::Top, 12.0, 4.0, &[Row::Clearance, Row::Top]), "{kind:?}: Top Z beside Top radius is still read");
        if !matches!(kind, Kind::Offset) {
            assert!(!same(Row::Bottom, -12.0, -4.0, &[Row::Clearance, Row::Bottom]), "{kind:?}: Bottom Z beside Bottom radius is still read");
        }
    }
}
