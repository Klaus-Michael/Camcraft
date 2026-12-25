//! #4798 (#4756, #4757): the drilling kernels keep the values that the
//! user enters - the peck depth, the dwell and the through depth - or
//! refuse them by name. One pinning test for each audit finding (#4653).

use super::tests::{circle, circle_cw, drill_tool, ring_walls};
use super::*;
use crate::cl::{MoveKind, Toolpath};
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::machining2d::GenError;
use crate::tools::Tool;
use crate::verify::Warning;

fn axial<'a>(tool: &'a Tool, holes: &'a [Hole], r_z: f64, cycle: CycleChoice) -> CycleParams<'a> {
    CycleParams {
        material_top: &[],
        through_clear: THROUGH_CLEAR,
        break_through_from: BreakThroughFrom::default(),
        clearance_z: r_z + 5.0,
        r_z,
        hop_z: None,
        bottom_z: None,
        cycle,
        peck: 0.0,
        dwell: 0.0,
        feed: 300.0,
        plunge_feed: 100.0,
        tool,
        holes, deep: None,
    }
}

fn radial<'a>(tool: &'a Tool, holes: &'a [CrossHole], cycle: CycleChoice) -> CrossParams<'a> {
    CrossParams {
        clearance_d: 2.0,
        r_d: 1.0,
        hop_d: None,
        bottom_d: None,
        cycle,
        peck: 0.0,
        dwell: 0.0,
        feed: 500.0,
        plunge_feed: 100.0,
        stock_r: 20.0,
        stock_z_max: None,
        tool,
        holes,
        through_clear: THROUGH_CLEAR,
        break_through_from: BreakThroughFrom::default(),
    }
}

fn cross_x(x: f64, floor_d: f64, through: bool) -> CrossHole {
    CrossHole { origin: Point3::new(x, 0.0, 0.0), dir: Point3::new(-1.0, 0.0, 0.0), radius: 5.0, entry_d: 0.0, floor_d, through }
}

fn plunge_ends(t: &Toolpath) -> Vec<Point3> {
    t.moves.iter().filter(|m| m.kind == MoveKind::Plunge).map(|m| m.to).collect()
}

fn min_x(t: &Toolpath) -> f64 {
    t.moves.iter().map(|m| m.to.x.min(m.from.x)).fold(f64::INFINITY, f64::min)
}

/// F2 (#4756): an entered peck below a quarter diameter is the peck. The
/// 0.25 d floor is part of the Auto rule only.
#[test]
fn audit_f2_user_peck_kept() {
    let tool = drill_tool(10.0);
    let hs = [Hole { xy: Point2::new(8.0, 8.0), radius: 5.0, entry_z: 1.0, floor_z: 0.0, through: false, stepped: false }];
    let mut p = axial(&tool, &hs, 10.0, CycleChoice::Peck);
    p.peck = 1.0;
    let t = drill(&p).unwrap();
    assert_eq!(t.cycles[0].peck, 1.0, "the cycle record states the entered peck");
    let z: Vec<f64> = plunge_ends(&t).iter().map(|q| q.z).collect();
    assert_eq!(z.len(), 10, "ten 1 mm pecks from R 10 to the floor at 0, got {z:?}");
    assert!(z.windows(2).all(|w| (w[0] - w[1] - 1.0).abs() < 1e-9), "each peck is 1 mm, got {z:?}");
    // The Auto rule is not changed: a peck of 0 picks 3 d.
    p.peck = 0.0;
    assert_eq!(drill(&p).unwrap().cycles[0].peck, 30.0);
}

/// F3 (#4756): the same rule in the radial kernel.
#[test]
fn audit_f3_cross_user_peck_kept() {
    let tool = drill_tool(10.0);
    let hs = [cross_x(20.0, -10.0, false)];
    let mut p = radial(&tool, &hs, CycleChoice::Peck);
    p.peck = 1.0;
    let t = cross_drill(&p).unwrap();
    let x: Vec<f64> = plunge_ends(&t).iter().map(|q| q.x).collect();
    assert!(x.len() >= 2, "a peck plan has more than one plunge, got {x:?}");
    assert!(x.windows(2).all(|w| (w[0] - w[1] - 1.0).abs() < 1e-9), "each peck is 1 mm, got {x:?}");
    assert_eq!(x.last().copied(), Some(10.0), "the last peck is at the floor");
}

/// F7 (#4756): the radial chain has no cycle record and no dwell move, so
/// a dwell cannot be posted. It is refused by name. It is not dropped.
#[test]
fn audit_f7_cross_dwell_refused() {
    let tool = drill_tool(10.0);
    let hs = [cross_x(15.0, -5.0, false)];
    let mut p = radial(&tool, &hs, CycleChoice::Drill);
    p.stock_r = 15.0;
    let plain = cross_drill(&p).unwrap();
    assert!(plain.cycles.is_empty(), "the radial chain has no cycle record");
    p.dwell = 2.0;
    match cross_drill(&p) {
        Err(GenError::Invalid(msg)) => {
            assert!(msg.contains("dwell") && msg.contains('2'), "the refusal names the dwell, got: {msg}");
        }
        Err(e) => panic!("the dwell refusal is an Invalid, got {e:?}"),
        Ok(t) => panic!(
            "dwell 2.0 gives the same chain as dwell 0 and no cycle record: same chain {}, cycles {}",
            t.moves == plain.moves,
            t.cycles.len()
        ),
    }
}

/// F4 (#4757): a through cross hole runs the full diameter past the far
/// face by the shared rule (`through_tip_run`): the clearance and the
/// drill point. `Tip` and a stated clearance are obeyed.
#[test]
fn audit_f4_cross_through_clears_full_diameter() {
    let tool = drill_tool(10.0);
    let point = drill_point_length(&tool).unwrap();
    let hs = [cross_x(20.0, -40.0, true)];
    let p = radial(&tool, &hs, CycleChoice::Drill);
    let t = cross_drill(&p).unwrap();
    let want = -20.0 - THROUGH_CLEAR - point;
    assert!((min_x(&t) - want).abs() < 1e-6, "min_x {}, wanted {want}", min_x(&t));
}

/// F6 (#4757): a through hole that a depth override stops short gets the
/// rest warning of a blind hole.
#[test]
fn audit_f6_through_rest_warned() {
    let mut mesh = ring_walls(&circle(0.0, 0.0, 10.0, 48), -15.0, 15.0);
    mesh.extend(ring_walls(&circle_cw(0.0, 0.0, 2.0, 48), -15.0, 15.0));
    let found = recognize(&mesh);
    assert_eq!(found.len(), 1, "one axial bore, got {found:?}");
    assert!(found[0].through && (found[0].floor_z + 15.0).abs() < 1e-9, "a through bore to z -15, got {found:?}");
    let tool = drill_tool(3.0);
    let mut p = axial(&tool, &found, 16.0, CycleChoice::Drill);
    p.bottom_z = Some(0.0);
    let path = drill(&p).unwrap();
    let warns = axial_warnings(&mesh, &path, 3.0, 0.01, 1.0);
    match warns.as_slice() {
        [Warning::Envelope { rest_mm, gouge_mm, .. }] => {
            assert!((rest_mm - 15.0).abs() < 1e-6 && *gouge_mm == 0.0, "rest 15 mm, got {warns:?}");
        }
        _ => panic!("one rest warning for the short through hole, got warnings {warns:?}"),
    }
    // A through hole drilled through stays quiet.
    p.bottom_z = None;
    let full = drill(&p).unwrap();
    assert!(axial_warnings(&mesh, &full, 3.0, 0.01, 1.0 + drill_point_length(&tool).unwrap()).is_empty());
}

/// A sub-ULP peck must refuse instead of allocating moves without end.
/// The child process lets the parent kill a regressed loop on timeout.
#[test]
fn tiny_entered_peck_without_depth_progress_is_refused() {
    const CHILD: &str = "CAMCRAFT_TINY_PECK_PIN_CHILD";
    if std::env::var_os(CHILD).is_some() {
        let tool = drill_tool(10.0);
        let hs = [Hole { xy: Point2::new(0.0, 0.0), radius: 5.0, entry_z: 100.0, floor_z: 99.0, through: false, stepped: false }];
        for cycle in [CycleChoice::Peck, CycleChoice::Deep] {
            let mut p = axial(&tool, &hs, 100.0, cycle);
            p.bottom_z = Some(100.0 - 1e-12);
            p.peck = 1e-15;
            let err = drill(&p).expect_err("a peck that rounds to zero must refuse");
            assert!(matches!(err, GenError::Invalid(ref message) if message.contains("a peck makes no progress")), "{err:?}");
        }
        return;
    }
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "drilling::tests_user_values::tiny_entered_peck_without_depth_progress_is_refused"])
        .env(CHILD, "1")
        .stdout(Stdio::piped())
        .spawn()
        .expect("start the isolated tiny-peck pin");
    let deadline = Instant::now() + Duration::from_secs(1);
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            let output = child.wait_with_output().expect("read the tiny-peck pin result");
            assert!(status.success(), "the isolated tiny-peck pin failed: {status}");
            assert!(String::from_utf8_lossy(&output.stdout).contains("1 passed; 0 failed"), "the child must execute the tiny-peck pin");
            break;
        }
        if Instant::now() >= deadline {
            child.kill().expect("stop the regressed peck loop");
            child.wait().expect("reap the tiny-peck pin");
            panic!("a tiny entered peck must return a named refusal without a hang");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}
