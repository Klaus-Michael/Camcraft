//! #4390: the steel law of a holder outline - each built-in holder keeps
//! it, and an outline edit or a STEP body that does not is refused by the
//! value: a point or a straight run inside the bore, an arc that bulges
//! into it, an outline short of the nose face or of the gauge line.

use super::super::Frame;
use super::*;
use crate::component::ADAPTIVE_PORT;
use crate::holder_library::{library, Clamp};
use crate::mesh_body::{MeshBody, MeshFormat};

const P: fn(f64, f64) -> SpunPoint = SpunPoint::line;

fn code(s: &str) -> ConnectionCode {
    ConnectionCode::parse(s).unwrap_or_else(|e| panic!("{s}: {e}"))
}

fn kind(csw: &str) -> ComponentKind {
    ComponentKind::AdaptiveItem { mcs: code("BT40"), csw: code(csw) }
}

/// A plain Ø50 cylinder holder, 60 mm from the nose to the gauge line,
/// with a bore stop.
fn held() -> ComponentGeometry {
    let body = ComponentBody::new(vec![P(0.0, 0.0), P(0.0, 25.0), P(60.0, 25.0), P(60.0, 0.0)], -60.0).expect("body");
    ComponentGeometry::axial(ADAPTIVE_PORT, 60.0, Some(body)).and_then(|g| g.with_stop(ADAPTIVE_PORT, 30.0)).expect("geometry")
}

fn refused(pts: Vec<SpunPoint>, csw: &str) -> OutlineError {
    match held().with_holder_outline(&kind(csw), ADAPTIVE_PORT, pts) {
        Ok(g) => panic!("accepted {:?}", g.body()),
        Err(e) => e,
    }
}

#[test]
fn each_builtin_holder_outline_keeps_the_steel() {
    let mut n = 0;
    for e in library() {
        let csw = match e.clamp {
            Clamp::DrillChuck { min_shank, max_shank, .. } => ConnectionCode::DrillChuck { min_shank, max_shank }.to_string(),
            Clamp::Er(er) => er.name.to_owned(),
            Clamp::Weldon { bore, .. } => format!("WELDON {bore}"),
            Clamp::Shrink { bore, .. } | Clamp::Hydraulic { bore, .. } => format!("CYL {bore}"),
        };
        let (Some(taper), Ok(csw)) = (e.taper, ConnectionCode::parse(&csw)) else { continue };
        let Ok(mcs) = ConnectionCode::parse(taper.name) else { continue };
        let k = ComponentKind::AdaptiveItem { mcs, csw };
        let g = ComponentGeometry::holder(&e, ADAPTIVE_PORT, e.gauge_len).expect("the library draws it");
        assert!(clamped_d(&k).is_some(), "{}: a clamp", e.name());
        g.holder_steel(&k, ADAPTIVE_PORT).unwrap_or_else(|err| panic!("{}: {err}", e.name()));
        let pts = g.body().expect("a body").profile().points().to_vec();
        assert_eq!(g.with_holder_outline(&k, ADAPTIVE_PORT, pts), Ok(g.clone()), "{}: its own outline lands as it is", e.name());
        n += 1;
    }
    assert!(n > 50, "built-in holders checked: {n}");
}

#[test]
fn an_outline_edit_keeps_the_ports_the_stop_and_the_base() {
    let g = held();
    let pts = vec![P(0.0, 0.0), P(0.0, 15.0), P(20.0, 15.0), P(30.0, 28.0), P(60.0, 28.0), P(60.0, 0.0)];
    let out = g.with_holder_outline(&kind("CYL 20"), ADAPTIVE_PORT, pts.clone()).expect("an outline outside the Ø20 bore");
    assert_eq!(out.ports(), g.ports());
    assert_eq!(out.stop(ADAPTIVE_PORT), Some(30.0));
    let body = out.body().expect("a body");
    assert_eq!((body.base(), body.profile().points()), (-60.0, pts.as_slice()));
}

#[test]
fn a_point_inside_the_bore_is_refused_with_its_value() {
    let e = refused(vec![P(0.0, 0.0), P(0.0, 15.0), P(20.0, 9.0), P(60.0, 25.0), P(60.0, 0.0)], "CYL 20");
    assert_eq!(e, OutlineError::InsideBore { above_nose: 20.0, r: 9.0, bore_d: 20.0 });
    let text = e.to_string();
    assert!(text.contains("20.000 mm above the nose face") && text.contains("9.000 mm") && text.contains("Ø20 mm bore"), "{text}");
    // An ER32 collet clamps up to Ø20, a Weldon bore its own diameter.
    assert!(matches!(refused(vec![P(0.0, 0.0), P(0.0, 9.5), P(60.0, 9.5), P(60.0, 0.0)], "ER32"), OutlineError::InsideBore { bore_d, .. } if bore_d == 20.0));
    assert!(matches!(refused(vec![P(0.0, 0.0), P(0.0, 5.0), P(60.0, 5.0), P(60.0, 0.0)], "WELDON 12"), OutlineError::InsideBore { bore_d, .. } if bore_d == 12.0));
    // A spun-profile refusal names the point.
    let e = refused(vec![P(0.0, 0.0), P(0.0, -3.0), P(60.0, 25.0), P(60.0, 0.0)], "CYL 20");
    assert!(e.to_string().contains("point 2 has a negative radius"), "{e}");
}

/// A long run at one constant radius inside the bore is checked like any
/// other segment: only a segment at one constant height is skipped.
#[test]
fn one_vertical_run_inside_the_bore_is_refused() {
    let e = refused(vec![P(0.0, 0.0), P(0.0, 8.0), P(60.0, 8.0), P(60.0, 0.0)], "CYL 20");
    assert_eq!(e, OutlineError::InsideBore { above_nose: 0.0, r: 8.0, bore_d: 20.0 });
    // The same run outside the bore lands.
    let pts = vec![P(0.0, 0.0), P(0.0, 10.5), P(60.0, 10.5), P(60.0, 0.0)];
    assert!(held().with_holder_outline(&kind("CYL 20"), ADAPTIVE_PORT, pts).is_ok());
}

#[test]
fn an_arc_into_the_bore_is_refused() {
    // Both ends of the arc are outside the Ø20 bore; it bulges in to r 5 (radius 25 over a 40 mm chord).
    let arc = SpunPoint { z: 10.0, r: 15.0, arc: -25.0 };
    let e = refused(vec![P(0.0, 0.0), P(0.0, 15.0), arc, P(50.0, 15.0), P(60.0, 25.0), P(60.0, 0.0)], "CYL 20");
    assert!(matches!(e, OutlineError::InsideBore { r, .. } if r < 10.0), "{e:?}");
}

#[test]
fn an_outline_short_of_the_nose_or_the_gauge_line_is_refused() {
    let e = refused(vec![P(5.0, 0.0), P(5.0, 25.0), P(60.0, 25.0), P(60.0, 0.0)], "CYL 20");
    assert!(matches!(e, OutlineError::StartsAboveNose { gap } if (gap - 5.0).abs() < 1e-9), "{e:?}");
    assert!(e.to_string().contains("5.000 mm above the nose face"), "{e}");
    let e = refused(vec![P(0.0, 0.0), P(0.0, 25.0), P(56.0, 25.0), P(56.0, 0.0)], "CYL 20");
    assert!(matches!(e, OutlineError::EndsBelowGauge { gap } if (gap - 4.0).abs() < 1e-9), "{e:?}");
    assert!(e.to_string().contains("4.000 mm below the gauge line"), "{e}");
}

#[test]
fn a_holder_without_a_clamp_or_a_port_is_not_this_law() {
    let narrow = ComponentBody::new(vec![P(0.0, 0.0), P(0.0, 2.0), P(60.0, 2.0), P(60.0, 0.0)], -60.0).expect("body");
    let g = ComponentGeometry::axial(ADAPTIVE_PORT, 60.0, Some(narrow)).expect("geometry");
    assert_eq!(g.holder_steel(&ComponentKind::AdaptiveItem { mcs: code("BT40"), csw: code("TTS") }, ADAPTIVE_PORT), Ok(()));
    assert_eq!(g.holder_steel(&kind("CYL 20"), "NONE"), Ok(()));
    let e = held().with_holder_outline(&kind("CYL 20"), "NONE", vec![P(0.0, 0.0), P(0.0, 25.0), P(60.0, 25.0), P(60.0, 0.0)]);
    assert_eq!(e, Err(OutlineError::NoPort("NONE".into())));
}

/// Our STEP box (20 x 20 mm, 40 mm tall, its envelope r 14.14 mm) with
/// its MCS on the top face and its port `CSW` at the bottom face.
fn step_box() -> MeshBody {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/tool_csys_box_iso13399.step");
    let s = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("fixture: {e}")).replace("\r\n", "\n");
    let s = s
        .replacen("#211 = CARTESIAN_POINT('', (0.0, 0.0, -40.0));", "#211 = CARTESIAN_POINT('', (0.0, 0.0, 0.0));", 1)
        .replacen("AXIS2_PLACEMENT_3D('CSW1_2',", "AXIS2_PLACEMENT_3D('CSW',", 1)
        .replacen("#231 = CARTESIAN_POINT('', (10.0, 0.0, -20.0));", "#231 = CARTESIAN_POINT('', (0.0, 0.0, -40.0));", 1);
    MeshBody::read(MeshFormat::Step, s.as_bytes()).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn a_step_body_keeps_the_steel_of_a_small_bore_and_not_of_a_large_one() {
    let g = step_box().spindle_geometry().unwrap_or_else(|e| panic!("{e}"));
    assert!(g.port(ADAPTIVE_PORT).is_some_and(|f: &Frame| (f.origin()[2] + 40.0).abs() < 1e-9));
    assert_eq!(g.holder_steel(&kind("CYL 20"), ADAPTIVE_PORT), Ok(()));
    let e = g.holder_steel(&kind("CYL 32"), ADAPTIVE_PORT).expect_err("the box is inside the Ø32 bore");
    assert!(matches!(e, OutlineError::InsideBore { bore_d, r, .. } if bore_d == 32.0 && r < 16.0), "{e:?}");
}
