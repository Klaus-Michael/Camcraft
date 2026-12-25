//! #7262: a ball pass tangent to a step, under a ceiling, past a thin
//! stock rib on the hidden step top. No finish scope. The rib misses the
//! lattice cell centre, and its edge stands nearer the pass than that
//! centre. The hidden-rest law reads the cutter at the cell centre (the
//! check of main), so the rest the pass leaves there blocks the post. A
//! reading at the rib witness alone finds it inside the gate, and passes.
//!
//! Gate map: covers camcraft_sim::verify (finish, law (f)) and
//! camcraft_sim::stock_sim (scan, scan_hidden, scan_hidden_stock).
//!
//! Provenance: our own fixture from the #7262 review; ball-to-point
//! distance from elementary solid geometry. No vendor material.

use camcraft_sim::cl::{Move, MoveKind, Toolpath};
use camcraft_sim::geo2d::Region;
use camcraft_sim::geometry::{Point3, Triangle, cube};
use camcraft_sim::verify::{Mode, ToolGeom, VerifyContext, Warning, verify_finish_envelope};

/// The ball radius.
const R: f64 = 3.0;
/// The finish tolerance.
const TOL: f64 = 0.04;
/// The lattice of the scan: cell `R / 8`, origin `-6 - (R + cell)`; the
/// centre of column 25 stands at x 0.1875, its first stock witness at
/// x 0.09375.
const CELL: f64 = R * 0.125;
const CENTRE_X: f64 = -6.0 - (R + CELL) + 25.5 * CELL;
/// The step wall: 0.03 mm short of the witness, inside column 25.
const WALL_X: f64 = CENTRE_X - 0.25 * CELL - 0.03;
/// The ball stops this far short of the wall: a tangent pass.
const CLEAR: f64 = 0.0025;

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn block(lo: Point3, hi: Point3) -> Vec<Triangle> {
    cube(lo, hi).facets.to_vec()
}

/// A low floor (top z -1) where the ball rolls, a step (top z 2) whose
/// wall stands at `WALL_X`, and a ceiling (z 9..10) that hides both tops.
fn part() -> Vec<Triangle> {
    let mut f = block(p(-6.0, -6.0, -2.0), p(-1.0, 6.0, -1.0));
    f.extend(block(p(WALL_X, -6.0, -2.0), p(6.0, 6.0, 2.0)));
    f.extend(block(p(-6.0, -6.0, 9.0), p(6.0, 6.0, 10.0)));
    f
}

/// The stock rib on the step top: x 0.07..0.12, over the witness and
/// clear of the cell centre, inside the same column.
fn rib() -> Vec<Triangle> {
    block(p(0.07, -0.4, 1.9), p(0.12, 0.4, 4.0))
}

/// One feed along y, the ball tip on the low floor, the ball centre at
/// the step-top height and `CLEAR` short of the step wall.
fn pass() -> Toolpath {
    let x = WALL_X - CLEAR - R;
    let m = Move::new(MoveKind::Feed, p(x, -2.0, -1.0), p(x, 2.0, -1.0), Some(500.0));
    Toolpath { moves: vec![m], ..Toolpath::default() }
}

fn tool() -> ToolGeom {
    ToolGeom {
        radius: R,
        nose_radius: 0.0,
        flute_len: 30.0,
        shank_radius: R,
        shank_len: 40.0,
        holder_radius: 20.0,
        holder_len: 60.0,
    }
}

fn judge(t: &Toolpath, model: &[Triangle], stock: &[Triangle]) -> Vec<Warning> {
    let g = tool();
    let region = Region::empty();
    let cx = VerifyContext {
        lathe_axis: None,
        region: &region,
        stock: None,
        model: Some(model),
        stock_model: Some(stock),
        finish_scope: None,
        tool: &g,
        cutter: None,
        mode: Mode::Envelope,
        stock_top_z: 4.0,
        rim_top_z: None,
        clearance_z: 20.0,
        stock_to_leave: 0.0,
        ball_leave: 0.0,
        gouge_tol: 0.01,
        model_excess: 0.0,
        file_tolerance: false,
        z_tol: 1e-6,
        finish_tol: Some(TOL),
        fixtures: &[],
        spindle: None,
        rims: &[],
        cone_holes: &[],
        corner_reliefs: &[],
        plunge_stepdown: None,
        // #5447: no ramp limit stated, so the ramp law stays silent.
        max_ramp_deg: None,
        level_stepdown: None,
        thin_stock: None,
        cap_solids: &[],
        open_centerline: false,
    };
    verify_finish_envelope(t, &cx)
}

/// The witness on the rib stands 0.0325 mm past the ball, inside the
/// sampled gate (tol + cell^2 / 2r = 0.0634 mm); the cell centre stands
/// 0.126 mm past it. The centre reading blocks the post. A reading at the
/// witness alone gives no warning.
#[test]
fn a_tangent_pass_past_a_rib_off_the_cell_centre_blocks() {
    let w = judge(&pass(), &part(), &rib());
    let rest = w.iter().find_map(|w| match w {
        Warning::Envelope { gouge_mm, rest_mm, .. } => Some((*gouge_mm, *rest_mm)),
        _ => None,
    });
    let Some((gouge, rest)) = rest else { panic!("no Envelope verdict: {w:?}") };
    assert!(gouge <= 0.01, "the pass is tangent, not a gouge: {gouge}");
    assert!(rest > 0.1, "the cell-centre rest must stand: {rest} ({w:?})");
    assert!(w.iter().any(Warning::blocks_post), "{w:?}");
}
