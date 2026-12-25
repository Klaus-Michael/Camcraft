//! A closed cross bore under a top-down ball finish: the stock standing in
//! the bore is beyond the reach of every upright pose of the ball (its body
//! would cut the part above the bore first), so it is not the pass's rest
//! and does not hold the post; it is named as an advisory. Before the fix
//! the hidden-rest half read the bore's full height (the stock in it) as
//! the pass's rest and blocked the post, whatever the pass picked. Stock a
//! pose of the cutter can reach - a lean, a body narrower than the ball, a
//! cavity taller than the body - still holds the post.
//!
//! Provenance: our own block-with-a-bore fixture (a 16-gon tunnel); the
//! reach argument is elementary geometry (`stock_sim::scan_reach`). No
//! vendor material.
//!
//! Gate map: covers camcraft_sim::stock_sim (scan, scan_hidden, scan_reach)
//! and camcraft_sim::verify (finish, upright_reach, warning, warning_text).

use camcraft_sim::cl::{Move, MoveKind, Toolpath};
use camcraft_sim::geo2d::{Loop, Point2, Region};
use camcraft_sim::geometry::{Point3, Triangle};
use camcraft_sim::stock_sim;
use camcraft_sim::verify::{verify, Cutter, Mode, ToolGeom, VerifyContext, Warning};

const R: f64 = 3.0;
const TOL: f64 = 0.02;
/// The block: X -20..20, Y -15..15, Z 0..20.
const X: f64 = 20.0;
const Y: f64 = 15.0;
const TOP: f64 = 20.0;
/// The bore along X: radius 3 about Y 0, Z 8 - 9 mm of part over it.
const BORE_R: f64 = 3.0;
const BORE_Z: f64 = 8.0;

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn quad(f: &mut Vec<Triangle>, a: Point3, b: Point3, c: Point3, d: Point3) {
    f.push(Triangle::new(a, b, c));
    f.push(Triangle::new(a, c, d));
}

/// The block with its bore: a closed shell, the bore a 16-gon tunnel open
/// at both X faces; each X face is four strips round the bore's square and
/// a fan from each corner of that square to the bore's quarter.
fn cross_bore_block() -> Vec<Triangle> {
    const N: usize = 16;
    let ring = |k: usize| {
        let a = std::f64::consts::TAU * k as f64 / N as f64;
        (BORE_R * a.cos(), BORE_Z + BORE_R * a.sin())
    };
    let mut f = Vec::new();
    quad(&mut f, p(-X, -Y, TOP), p(X, -Y, TOP), p(X, Y, TOP), p(-X, Y, TOP));
    quad(&mut f, p(-X, -Y, 0.0), p(-X, Y, 0.0), p(X, Y, 0.0), p(X, -Y, 0.0));
    quad(&mut f, p(-X, -Y, 0.0), p(X, -Y, 0.0), p(X, -Y, TOP), p(-X, -Y, TOP));
    quad(&mut f, p(X, Y, 0.0), p(-X, Y, 0.0), p(-X, Y, TOP), p(X, Y, TOP));
    for k in 0..N {
        let ((ya, za), (yb, zb)) = (ring(k), ring(k + 1));
        quad(&mut f, p(-X, ya, za), p(-X, yb, zb), p(X, yb, zb), p(X, ya, za));
    }
    let (lo, hi) = (BORE_Z - BORE_R, BORE_Z + BORE_R);
    for x in [-X, X] {
        let w = |y: f64, z: f64| p(x, y, z);
        quad(&mut f, w(-Y, 0.0), w(Y, 0.0), w(Y, lo), w(-Y, lo));
        quad(&mut f, w(-Y, hi), w(Y, hi), w(Y, TOP), w(-Y, TOP));
        quad(&mut f, w(-Y, lo), w(-BORE_R, lo), w(-BORE_R, hi), w(-Y, hi));
        quad(&mut f, w(BORE_R, lo), w(Y, lo), w(Y, hi), w(BORE_R, hi));
        for k in 0..N {
            let (sy, sz) = [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)][k / (N / 4)];
            let ((ya, za), (yb, zb)) = (ring(k), ring(k + 1));
            f.push(Triangle::new(w(sy * BORE_R, BORE_Z + sz * BORE_R), w(ya, za), w(yb, zb)));
        }
    }
    f
}

/// The raw stock: the whole block, the bore full of material.
fn block_stock() -> Vec<Triangle> {
    let mut f = Vec::new();
    let (a, b) = (p(-X, -Y, 0.0), p(X, Y, TOP + 0.5));
    quad(&mut f, p(a.x, a.y, b.z), p(b.x, a.y, b.z), p(b.x, b.y, b.z), p(a.x, b.y, b.z));
    quad(&mut f, p(a.x, a.y, a.z), p(a.x, b.y, a.z), p(b.x, b.y, a.z), p(b.x, a.y, a.z));
    quad(&mut f, p(a.x, a.y, a.z), p(b.x, a.y, a.z), p(b.x, a.y, b.z), p(a.x, a.y, b.z));
    quad(&mut f, p(b.x, a.y, a.z), p(b.x, b.y, a.z), p(b.x, b.y, b.z), p(b.x, a.y, b.z));
    quad(&mut f, p(b.x, b.y, a.z), p(a.x, b.y, a.z), p(a.x, b.y, b.z), p(b.x, b.y, b.z));
    quad(&mut f, p(a.x, b.y, a.z), p(a.x, a.y, a.z), p(a.x, a.y, b.z), p(a.x, b.y, b.z));
    f
}

/// A parallel finish over the top face: rows along X at stepover 1.2,
/// the ball's tip `lift` over the face, `axis` its pose (None: upright).
fn raster(lift: f64, axis: Option<[f64; 3]>) -> Toolpath {
    let z = TOP + lift;
    let mut moves = vec![Move::new(MoveKind::Rapid, p(-X - 4.0, -Y, 40.0), p(-X - 4.0, -Y, z), None)];
    let rows = (2.0 * Y / 1.2).round() as usize;
    for k in 0..=rows {
        let y = -Y + 1.2 * k as f64;
        let (a, b) = if k % 2 == 0 { (-X - 4.0, X + 4.0) } else { (X + 4.0, -X - 4.0) };
        if k > 0 {
            let prev = -Y + 1.2 * (k - 1) as f64;
            moves.push(Move::new(MoveKind::Feed, p(a, prev, z), p(a, y, z), Some(1200.0)));
        }
        moves.push(Move::new(MoveKind::Feed, p(a, y, z), p(b, y, z), Some(1200.0)));
    }
    for m in &mut moves {
        m.axis = axis;
    }
    Toolpath { moves, cycles: Vec::new(), notes: Vec::new(), comps: Vec::new(), threads: Vec::new(), probes: Vec::new(), breaks: Vec::new(), plasma: None, skipped: 0, lost: Vec::new() }
}

fn region() -> Region {
    let l = Loop::new(vec![Point2::new(-X, -Y), Point2::new(X, -Y), Point2::new(X, Y), Point2::new(-X, Y)]);
    match l.and_then(|l| Region::new(vec![l])) {
        Ok(r) => r,
        Err(e) => panic!("region: {e:?}"),
    }
}

/// A ball of radius 3: 20 mm of flutes, then a shank of `shank_radius`.
fn ball(shank_radius: f64) -> ToolGeom {
    ToolGeom { radius: R, nose_radius: 0.0, flute_len: 20.0, shank_radius, shank_len: 40.0, holder_radius: 22.0, holder_len: 35.0 }
}

/// The finish envelope's warnings for `path` with the ball `tool` over the
/// cross-bore block in the block stock.
fn judge(path: &Toolpath, tool: &ToolGeom) -> Vec<Warning> {
    let (part, stock, wall) = (cross_bore_block(), block_stock(), region());
    let mut cutter = Cutter::flat(tool);
    cutter.corner_r = cutter.radius;
    let cx = VerifyContext {
        region: &wall,
        model: Some(&part),
        stock_model: Some(&stock),
        tool,
        cutter: Some(cutter),
        mode: Mode::Envelope,
        stock_top_z: TOP + 0.5,
        clearance_z: 40.0,
        gouge_tol: 0.01,
        z_tol: 1e-6,
        finish_tol: Some(TOL),
        ..Default::default()
    };
    verify(path, &cx)
}

fn envelope_rest(warns: &[Warning]) -> Option<f64> {
    warns.iter().find_map(|w| match w {
        Warning::Envelope { rest_mm, .. } => Some(*rest_mm),
        _ => None,
    })
}

#[test]
fn stock_in_a_closed_cross_bore_is_beyond_an_upright_ball_and_does_not_hold_the_post() {
    // Before the fix: "finish envelope: 5.99 mm rest left at X.. Y0.." -
    // the stock filling the bore read as the pass's rest, the post held.
    let warns = judge(&raster(0.0, None), &ball(R));
    let blocking: Vec<&Warning> = warns.iter().filter(|w| w.blocks_post()).collect();
    assert!(blocking.is_empty(), "nothing an upright ball can reach is left: {blocking:?}");
    let beyond: Vec<_> = warns
        .iter()
        .filter_map(|w| match w {
            Warning::BeyondReach { mm, y, .. } => Some((*mm, *y, w)),
            _ => None,
        })
        .collect();
    let [(mm, y, w)] = beyond[..] else {
        panic!("the bore's stock is named once, as beyond reach: {warns:?}");
    };
    assert!(mm > 5.0 && mm <= 2.0 * BORE_R + 0.01, "the bore's height of stock, got {mm}");
    assert!(y.abs() < BORE_R, "named in the bore, got Y{y}");
    assert!(!w.blocks_post());
    let text = w.to_string();
    assert!(text.contains("left hidden under the part at X") && text.contains("the post is not held"), "{text}");
}

#[test]
fn the_scan_reads_the_bore_apart_from_the_rest_and_keeps_the_gouge() {
    let (part, stock) = (cross_bore_block(), block_stock());
    let moves = raster(0.0, None).moves;
    let old = stock_sim::envelope_scan_with_stock(&part, Some(&stock), &moves, R, TOL).expect("old");
    let new = stock_sim::envelope_scan_upright(&part, Some(&stock), &moves, R, TOL, 95.0).expect("upright");
    assert!(old.rest_mm > 5.0, "the hidden-rest law reads the bore's stock: {}", old.rest_mm);
    assert_eq!(old.beyond_reach_mm, 0.0, "the old scan reads no reach");
    assert!(new.rest_mm < TOL, "the pass left nothing it can reach: {}", new.rest_mm);
    assert_eq!(new.beyond_reach_mm.to_bits(), old.rest_mm.to_bits(), "the same law, read apart");
    assert_eq!(new.gouge_mm.to_bits(), old.gouge_mm.to_bits());
    assert_eq!(new.scallop_mm.to_bits(), old.scallop_mm.to_bits());
}

#[test]
fn a_leaning_pass_keeps_the_hidden_rest_and_holds_the_post() {
    // A lean is a pose the reach law does not speak for: the scan reads as
    // before, bit for bit, and the stock in the bore still holds the post.
    let (part, stock) = (cross_bore_block(), block_stock());
    let lean = [0.0, 0.5, 0.866_025_403_784_438_6];
    let moves = raster(R * (1.0 - lean[2]), Some(lean)).moves;
    let old = stock_sim::envelope_scan_with_stock(&part, Some(&stock), &moves, R, TOL).expect("old");
    let new = stock_sim::envelope_scan_upright(&part, Some(&stock), &moves, R, TOL, 95.0).expect("upright");
    assert!(old.rest_mm > 5.0, "{}", old.rest_mm);
    assert_eq!(new.rest_mm.to_bits(), old.rest_mm.to_bits());
    assert_eq!(new.beyond_reach_mm, 0.0);
    let warns = judge(&raster(R * (1.0 - lean[2]), Some(lean)), &ball(R));
    let rest = envelope_rest(&warns).expect("the hidden rest still reads");
    assert!(rest > 5.0, "the bore's stock, got {rest}");
    assert!(warns.iter().any(|w| matches!(w, Warning::Envelope { .. }) && w.blocks_post()), "{warns:?}");
    assert!(!warns.iter().any(|w| matches!(w, Warning::BeyondReach { .. })), "{warns:?}");
}

#[test]
fn a_ball_on_a_narrow_shank_keeps_the_hidden_rest_and_holds_the_post() {
    // Flutes one ball diameter long on a shank narrower than the ball:
    // nothing proves the body meets the roof, so the stock in the bore is
    // still the pass's.
    let mut tool = ball(2.0);
    tool.flute_len = 2.0 * R;
    let warns = judge(&raster(0.0, None), &tool);
    let rest = envelope_rest(&warns).expect("the hidden rest still reads");
    assert!(rest > 5.0, "the bore's stock, got {rest}");
    assert!(warns.iter().any(|w| matches!(w, Warning::Envelope { .. }) && w.blocks_post()), "{warns:?}");
    assert!(!warns.iter().any(|w| matches!(w, Warning::BeyondReach { .. })), "{warns:?}");
}

#[test]
fn a_cavity_taller_than_the_body_keeps_the_hidden_rest() {
    let (part, stock) = (cross_bore_block(), block_stock());
    let moves = raster(0.0, None).moves;
    // Through the bore's middle the roof stands 6 mm over its floor: a body
    // 2r + 5 long need not meet it there, so that stock stays rest (only
    // the thin chords near the bore's sides are beyond this body's reach).
    let short = stock_sim::envelope_scan_upright(&part, Some(&stock), &moves, R, TOL, 2.0 * R + 5.0).expect("short");
    assert!(short.rest_mm > 5.0, "{}", short.rest_mm);
    assert!(short.beyond_reach_mm < 5.0, "{}", short.beyond_reach_mm);
}

#[test]
fn scoped_upright_reach_skips_bore_outside_scope_and_keeps_it_inside() {
    let rect = |y0: f64, y1: f64| {
        Loop::new(vec![Point2::new(-X, y0), Point2::new(X, y0), Point2::new(X, y1), Point2::new(-X, y1)])
            .and_then(|l| Region::new(vec![l]))
            .expect("scope rect")
    };
    let (part, stock, wall) = (cross_bore_block(), block_stock(), region());
    let path = raster(0.0, None);
    let outside = rect(6.0, 14.0);
    let inside = rect(-4.0, 4.0);
    let clear = stock_sim::envelope_scan_upright_scope(&part, Some(&stock), Some(&outside), &path.moves, R, TOL, 95.0).expect("outside scope");
    assert_eq!(clear.beyond_reach_mm, 0.0, "out-of-scope bore must emit no beyond-reach: {clear:?}");
    assert!(clear.rest_mm < TOL, "out-of-scope bore must emit no rest: {clear:?}");
    let hit = stock_sim::envelope_scan_upright_scope(&part, Some(&stock), Some(&inside), &path.moves, R, TOL, 95.0).expect("inside scope");
    assert!(hit.beyond_reach_mm > 5.0, "in-scope bore must still read beyond reach: {hit:?}");
    assert!(hit.rest_mm < TOL, "in-scope bore is beyond reach, not blocking rest: {hit:?}");
    let tool = ball(R);
    let mut cutter = Cutter::flat(&tool);
    cutter.corner_r = cutter.radius;
    let cx = VerifyContext {
        region: &wall, model: Some(&part), stock_model: Some(&stock), finish_scope: Some(&outside),
        tool: &tool, cutter: Some(cutter), mode: Mode::Envelope,
        stock_top_z: TOP + 0.5, clearance_z: 40.0, gouge_tol: 0.01, z_tol: 1e-6, finish_tol: Some(TOL),
        ..Default::default()
    };
    let warns = verify(&path, &cx);
    assert!(
        warns.iter().all(|w| !w.blocks_post() && !matches!(w, Warning::BeyondReach { .. })),
        "verify with finish_scope outside bore must emit neither blocking rest nor BeyondReach: {warns:?}"
    );
}
