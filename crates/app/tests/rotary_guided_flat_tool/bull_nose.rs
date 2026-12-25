//! #8210: Rotary Guided takes the bull nose again. #8120 refused it by
//! name because a turning Guided pass read a false `Gouge` on the bull's
//! corner (#8168: the twisted hexagonal bar, BB-0600-R1, tolerance
//! 0.01 mm, true depth about 0.0002 mm); #8190 reads that corner on the
//! cutter's core at the true depth. Here the same program is proved and
//! judged clean on its real shape, its passes turn, and a real bull-nose
//! cut past the allowance on those same turning passes is still a
//! `Gouge`.
//!
//! Provenance: our own fixtures (`common::twisted_bar`); the verifier's
//! own entry point (`verify::verify`).

use camcraft_app::cl::{MoveKind, Toolpath};
use camcraft_app::commands::{GenerateOperation, History, LoadMachine, SetOperationDoNotTouch};
use camcraft_app::model;
use camcraft_app::multiaxis::RotaryLead;
use camcraft_app::operation::{DoNotTouch, FeatureSel, GeoSel, OpParams};
use camcraft_app::geo2d::{Loop, Point2, Region};
use camcraft_app::geometry::{Point3, Triangle};
use camcraft_app::verify::{verify, Cutter, Mode, VerifyContext, Warning};

use super::{catalog_tool, generate, guided, judged_clean_and_held, laid_bar, refused, twisted, MICROARC};
use super::common::twisted_bar::{self, hand_change};

const BULL: &str = "BB-0600-R1";
/// The op's tolerance in `guided`: the allowance the verifier reads.
const TOL: f64 = 0.01;

/// The angle between the poses of move `i - 1` and move `i` (radians):
/// the turn of move `i`.
fn turn(path: &Toolpath, i: usize) -> f64 {
    let (Some(a), Some(b)) = (i.checked_sub(1).and_then(|j| path.moves[j].axis), path.moves[i].axis) else { return 0.0 };
    (a[0] * b[0] + a[1] * b[1] + a[2] * b[2]).clamp(-1.0, 1.0).acos()
}

/// The feed moves whose pose turns by more than a micro-radian.
fn turning_feeds(path: &Toolpath) -> Vec<usize> {
    (0..path.moves.len()).filter(|&i| path.moves[i].kind == MoveKind::Feed && turn(path, i) > 1e-6).collect()
}

/// The #8168 program: the bull nose finishing the twisted hexagonal bar
/// along its helical crease at 0.01 mm.
fn bull_program() -> (Toolpath, Vec<Warning>) {
    generate(&twisted(BULL, guided(|_| {}))).unwrap_or_else(|e| panic!("{BULL} generates: {e}"))
}

#[test]
fn a_bull_nose_finishes_the_twisted_hexagonal_bar_judged_on_its_real_shape() {
    let got = bull_program();
    // Before #8190 this program read `Gouge` on a turning pass (#8168).
    judged_clean_and_held(&got, BULL);
    let turning = turning_feeds(&got.0);
    assert!(turning.len() > 100, "the passes turn on the twisting guide: {} turning feeds", turning.len());
}

/// The twisted bar with every point moved out from the axis by `d` (its
/// flats rise by `d cos 30`), the cutter's tips left where they were.
fn grown_bar(d: f64) -> Vec<Triangle> {
    let out = |p: Point3| {
        let r = p.y.hypot(p.z);
        if r < 1e-9 { p } else { Point3::new(p.x, p.y * (r + d) / r, p.z * (r + d) / r) }
    };
    twisted_bar::bar(0, hand_change).into_iter().map(|t| Triangle::new(out(t.a), out(t.b), out(t.c))).collect()
}

/// The verifier's reading of `path` against `facets` with the real bull
/// nose at the op's tolerance, under the rotary kinds' mode.
fn judge(path: &Toolpath, facets: &[Triangle]) -> Vec<Warning> {
    let tool = catalog_tool(BULL);
    let geom = tool.geom();
    let h = 50.0;
    let square = Loop::new(vec![Point2::new(-h, -h), Point2::new(h, -h), Point2::new(h, h), Point2::new(-h, h)]);
    let region = square.and_then(|l| Region::new(vec![l])).expect("region");
    let cx = VerifyContext {
        region: &region,
        model: Some(facets),
        tool: &geom,
        mode: Mode::Rotary,
        stock_top_z: 6.2,
        clearance_z: 25.0,
        gouge_tol: TOL,
        z_tol: 1e-6,
        finish_tol: Some(TOL),
        cutter: Some(Cutter::of(&tool)),
        ..Default::default()
    };
    verify(path, &cx)
}

fn gouges(w: &[Warning]) -> Vec<usize> {
    w.iter().filter_map(|w| if let Warning::Gouge { at } = w { Some(*at) } else { None }).collect()
}

#[test]
fn a_bull_nose_cut_past_the_allowance_on_a_turning_guided_pass_is_a_gouge() {
    let (path, _) = bull_program();
    // The harness reads the generated program as the generator's verdict did.
    let clean = judge(&path, &twisted_bar::bar(0, hand_change));
    assert!(gouges(&clean).is_empty(), "the proved program reads clean here too: {clean:?}");
    // The flats rise by 1.5 x the allowance (0.015 mm) under the same
    // program: every pass now cuts past it, and a turning pass reads it.
    let deep = judge(&path, &grown_bar(1.5 * TOL / 30f64.to_radians().cos()));
    let at = gouges(&deep);
    let turning = turning_feeds(&path);
    assert!(at.iter().any(|i| turning.contains(i)), "a bull-nose cut 1.5 x past the allowance on a turning pass is a gouge: {at:?}");
}

/// A flute that ends exactly at the top of the corner (flute == corner
/// radius) is taken, and judged on its real shape end to end: #8190
/// erodes it exactly (`posed_erode::eroded`, `cr <= top`). A reading that
/// fell back to the radial one would read the false `Gouge` of #8168.
#[test]
fn a_flush_flute_bull_nose_finishes_the_twisted_bar_judged_on_its_real_shape() {
    let mut t = catalog_tool(BULL);
    t.flute_len = t.corner_r;
    let world = twisted_bar::world_with_tool("FLUSH-BULL", t, 0, hand_change, guided(|_| {}), |w, h| {
        h.execute(w, LoadMachine::builtin(w, MICROARC).expect("machine"))
    });
    let got = generate(&world).unwrap_or_else(|e| panic!("a flush flute generates: {e}"));
    judged_clean_and_held(&got, "FLUSH-BULL");
    assert!(turning_feeds(&got.0).len() > 100, "the passes turn on the twisting guide");
}

/// The bull nose meets the same refusals as the flat end mill, by its
/// own name, and its program is held at the post.
#[test]
fn the_bull_nose_is_refused_by_name_where_the_flat_end_mill_is_and_held_at_the_post() {
    let set = |f: fn(&mut OpParams)| guided(f);
    for (what, p) in [
        ("a stock to leave", set(|p| if let OpParams::RotaryGuided { stock_to_leave, .. } = p { *stock_to_leave = 0.2 })),
        ("a stepdown", set(|p| if let OpParams::RotaryGuided { stepdown, .. } = p { *stepdown = Some(1.0) })),
        ("a lateral shift", set(|p| if let OpParams::RotaryGuided { lateral_shift, .. } = p { *lateral_shift = 1.0 })),
        ("a pass lead", set(|p| if let OpParams::RotaryGuided { pass_lead, .. } = p { *pass_lead = RotaryLead::Tangential { radius: 2.0 } })),
    ] {
        let msg = refused(&laid_bar(BULL, p));
        assert!(msg.contains(&format!("Rotary Guided with a bull-nose tool: {what}")), "{what}: {msg}");
    }
    let world = laid_bar(BULL, guided(|_| {}));
    let bar = model::find_by_name(&world, "bar").expect("bar");
    let face = model::features_of(&world, &bar).expect("features").faces.first().expect("a face").id;
    let picks = vec![GeoSel { entity: "bar".into(), feature: FeatureSel::Face(face) }];
    History::default().execute(&world, SetOperationDoNotTouch::new(&world, "OP", DoNotTouch { clearance: 0.5, picks }).expect("the kind takes the items"));
    let msg = refused(&world);
    assert!(msg.contains("Rotary Guided with a bull-nose tool: \"Do not touch\" items"), "{msg}");
    // The post hold.
    let world = laid_bar(BULL, guided(|_| {}));
    History::default().execute(&world, GenerateOperation::new(&world, "OP").expect("generate"));
    twisted_bar::state_pivot(&world);
    let e = camcraft_app::posting::post_setup_unwritten(&world).map(|_| ()).expect_err("held");
    assert!(e.contains("flat or bull-nose rest unmeasured"), "{e}");
}
