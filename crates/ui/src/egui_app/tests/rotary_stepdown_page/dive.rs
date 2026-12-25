//! #8033, second pre-review: a Spiral stepdown level that dives down a
//! wall is an advisory warning, shown everywhere a warning line is - the
//! operation reads Review, its status lines and its Issues row name the
//! level, and the post is not held. On a plain round bar there is no
//! dive and the operation stays Up to date.
//! Provenance: our own fixture (a revolved bar along X); no vendor
//! material.

use super::super::*;
use crate::operation_state::{OperationState, Word};
use camcraft_app::commands::{AddTool, CreateOperation, ImportModel, LoadMachine, SetStock};
use camcraft_app::geometry::{feature, quat_from_axis_angle, Mesh, Point3, Triangle};
use camcraft_app::multiaxis::{RotaryLinkStyle, DIVE_WORDS};
use camcraft_app::operation::{FeatureSel, GeoSel, Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;

const L: f64 = 6.0;

/// A closed body of revolution about X from its (x, R) profile, capped.
fn revolved(prof: &[(f64, f64)]) -> Vec<Triangle> {
    let n = 96;
    let at = |k: usize, (x, r): (f64, f64)| {
        let th = std::f64::consts::TAU * (k % n) as f64 / n as f64;
        Point3::new(x, r * th.cos(), r * th.sin())
    };
    let (first, last) = (prof[0], prof[prof.len() - 1]);
    let mut f = Vec::new();
    for k in 0..n {
        for w in prof.windows(2) {
            f.push(Triangle::new(at(k, w[0]), at(k, w[1]), at(k + 1, w[1])));
            f.push(Triangle::new(at(k, w[0]), at(k + 1, w[1]), at(k + 1, w[0])));
        }
        f.push(Triangle::new(Point3::new(last.0, 0.0, 0.0), at(k, last), at(k + 1, last)));
        f.push(Triangle::new(Point3::new(first.0, 0.0, 0.0), at(k + 1, first), at(k, first)));
    }
    f
}

/// The shell with a Spiral Rotary Flow over the bar's two end rings, at
/// a 1 mm radial stepdown in a d22 blank, generated at `stepover`.
fn generated(prof: &[(f64, f64)], stepover: f64) -> (ShellUi, flecs_ecs::prelude::Entity) {
    let mut sh = ShellUi::blank();
    let st = &mut sh.state;
    let w = &st.world;
    let tool = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "BN-0300").map(|(_, t)| t).expect("ball");
    st.history.execute(w, AddTool::new(w, "BN-0300", tool).expect("tool"));
    st.history.execute(w, LoadMachine::builtin(w, "Tormach 770MX + microARC 4").expect("machine"));
    let loc = Location { pos: Point3::new(-L, 0.0, 0.0), rot: quat_from_axis_angle(1, std::f64::consts::FRAC_PI_2) };
    st.history.execute(w, SetStock::new(w, StockShape::Cylinder { diameter: 22.0, height: 2.0 * L }, loc).expect("blank"));
    st.history.execute(w, ImportModel::from_mesh("bar", Mesh::from_facets(revolved(prof))));
    let bar = model::find_by_name(w, "bar").expect("bar");
    let f = model::features_of(w, &bar).expect("features");
    let mut rings: Vec<(f64, GeoSel)> = feature::chains(&f)
        .into_iter()
        .filter_map(|c| {
            let pts = feature::chain_points(&f, &c);
            let x = pts.first()?[0];
            let ring = pts.len() > 10 && pts.iter().all(|p| (p[0] - x).abs() < 1e-4 && (p[1].hypot(p[2]) - 10.0).abs() < 1e-3);
            ring.then(|| (x, GeoSel { entity: "bar".into(), feature: FeatureSel::Chain(c.id) }))
        })
        .collect();
    rings.sort_by(|a, b| a.0.total_cmp(&b.0));
    let ends = vec![rings.first().expect("a ring").1.clone(), rings.last().expect("a ring").1.clone()];
    let params = OpParams::RotaryFlow {
        tolerance: 0.05,
        stepover: Some(stepover),
        clearance_z: Height::fixed(25.0),
        retract_z: None,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        link_style: RotaryLinkStyle::Spiral,
        lateral_shift: 0.0,
        lead_deg: 0.0,
        lag_deg: 0.0,
        max_tilt_deg: 60.0,
        stated_axis: None,
        stock_to_leave: 0.0,
        stepdown: Some(1.0),
        max_passes: None,
        pass_lead: Default::default(),
    };
    st.history.execute(w, CreateOperation::new(w, "Rotary Flow", "BN-0300", SrcRef::Selection(ends), params).expect("create"));
    st.generate_now_or_queue("Rotary Flow".into());
    st.doc_version += 1;
    let op = model::find_by_name(&st.world, "Rotary Flow").expect("op");
    assert!(model::toolpath_of(&st.world, &op).is_some(), "generated");
    (sh, op)
}

#[test]
fn a_spiral_level_that_dives_into_a_groove_is_a_warning_on_the_op_and_in_issues() {
    // R 10, a groove 4 mm wide down to R 6.
    let (sh, op) = generated(&[(-L, 10.0), (-2.0, 10.0), (-2.0, 6.0), (2.0, 6.0), (2.0, 10.0), (L, 10.0)], 0.5);
    let st = &sh.state;
    let s = OperationState::read(st, &op);
    assert_eq!(s.word, Word::Review, "a dive under the level above is a warning");
    assert_eq!(s.refusing, 0, "advisory: the post is not held");
    let notes = model::toolpath_of(&st.world, &op).expect("path").path.notes.clone();
    let lines = crate::egui_app::approach_page::entry_status_lines(&notes);
    let named = |t: &str| t.contains(DIVE_WORDS) && (t.contains("the level outside") || t.contains("the last level"));
    assert!(lines.iter().any(|l| l.starts_with("warning: ") && named(l)), "the op page's status lines: {lines:?}");
    let rows = crate::egui_app::issues_card::rows::collect(st);
    assert!(rows.iter().any(|r| r.cause.starts_with("Rotary Flow") && named(&r.cause)), "the Issues row names the level: {:?}", rows.iter().map(|r| &r.cause).collect::<Vec<_>>());
}

/// The Issues row of the generated operation whose cause starts with its name.
fn row_of(st: &crate::state::State) -> String {
    crate::egui_app::issues_card::rows::collect(st).into_iter().map(|r| r.cause).find(|c| c.starts_with("Rotary Flow")).expect("an Issues row for the op")
}

#[test]
fn a_groove_that_also_has_a_verify_warning_still_names_the_dive_in_its_issues_row() {
    // The same groove at a 2 mm stepover: the Scallop warning of the wide
    // stepover (1 warning) and the dive notes (#8033 r3).
    let (sh, op) = generated(&[(-L, 10.0), (-2.0, 10.0), (-2.0, 6.0), (2.0, 6.0), (2.0, 10.0), (L, 10.0)], 2.0);
    let s = OperationState::read(&sh.state, &op);
    assert_eq!((s.word, s.warnings, s.refusing), (Word::Review, 1, 0), "one verify warning, the post not held");
    let row = row_of(&sh.state);
    assert!(row.starts_with("Rotary Flow has 1 warning to review."), "{row}");
    assert!(row.contains("warning: ") && row.contains(DIVE_WORDS), "the row names the dive level beside the warning count: {row}");
}

#[test]
fn on_a_plain_bar_the_spiral_stepdown_stays_up_to_date() {
    let (sh, op) = generated(&[(-L, 10.0), (L, 10.0)], 0.5);
    let st = &sh.state;
    let notes = model::toolpath_of(&st.world, &op).expect("path").path.notes.clone();
    assert!(notes.iter().all(|n| !n.contains(DIVE_WORDS)), "{notes:?}");
    assert_eq!(OperationState::read(st, &op).word, Word::UpToDate, "{:?}", crate::egui_app::issues_card::rows::collect(st).iter().map(|r| &r.cause).collect::<Vec<_>>());
}
