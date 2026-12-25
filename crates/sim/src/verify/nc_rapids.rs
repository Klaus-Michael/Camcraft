//! Program-order rapid-vs-stock probing over a [`Dexel`] stock grid (#5770).
//! Provenance: CamCraft's own dexel column model (`stock_sim::Dexel`) and
//! cutter-footprint rapid law (`verify::rapids`, `verify::probe::Cutter`);
//! no vendor material consulted.

use super::probe::Cutter;
use super::types::Warning;
use crate::cl::Move;
use crate::geo2d::Point2;
use crate::stock_sim::{Dexel, SimOp, StockError};
#[path = "nc_cut.rs"]
mod nc_cut;
use nc_cut::cut;
#[path = "nc_plunge.rs"]
mod nc_plunge;
pub use nc_plunge::{PlungeChain, PlungeFault, PlungeTool};

/// Maximum 3D stations sampled along one rapid segment before failing closed,
/// matching `verify::rapids::MAX_STATIONS`.
const MAX_STATIONS: usize = 1 << 18;

/// Smallest station spacing along a rapid segment, mm.
const MIN_STEP: f64 = 0.01;

/// Column-scan stations for one program (#6030). A cleared floor is
/// proved from tile heights and spends none. One fine rapid beside
/// standing stock is about 2000 stations (review of #5843); 8192 is a
/// few of those, then the rest of the program is named not judged.
const PROGRAM_STATIONS: usize = 8192;

#[derive(Clone, Copy, PartialEq, Eq)]
enum RapidProbe {
    Clear,
    Hit,
    NotJudged,
}

struct StationBudget {
    left: usize,
    spent: bool,
}

/// One section's cutting op and judged cutter geometry for [`simulate_and_check_rapids`].
pub struct StockRapidSection<'a> {
    pub op: SimOp<'a>,
    pub cutter: Cutter,
    /// What the straight plunge law reads (#7967); `None` does not judge it.
    pub plunge: Option<PlungeTool>,
    /// Probe each feed, plunge and arc against the stock still standing (#7966).
    pub watch_spindle: bool,
    /// True when this section continues an open straight plunge from the
    /// preceding section (same tool, work offset, origin and A index, #7967).
    pub continue_plunge: bool,
}

/// Rapid warnings, plus the non-rapid moves that met stock while [`StockRapidSection::watch_spindle`].
pub struct RapidStockOut {
    pub warnings: Vec<(usize, Vec<Warning>)>,
    /// (section index, move index) of a feed, plunge or arc whose flute met stock.
    pub spindle_hits: Vec<(usize, usize)>,
    /// (section index, move index) whose probe did not finish: the move is too long.
    pub spindle_unjudged: Vec<(usize, usize)>,
    /// (section index, move index) of a watched move within the grid's resolution of
    /// standing stock: a cut thinner than a cell or a touch. Not a hit, and not clear.
    pub spindle_near: Vec<(usize, usize)>,
    /// The first watched move that the program's station budget (#6030) did not reach.
    /// It and each later watched move are not judged.
    pub spindle_spent: Option<(usize, usize)>,
}

#[path = "nc_spindle.rs"]
mod spindle;

/// Simulate every section's cuts into `dex` in program order while checking
/// each `MoveKind::Rapid` against the stock standing immediately before it,
/// and each straight feed plunge by the plunge law (`nc_plunge`, #7967): a
/// plunge at a rim that the probe cannot read is [`Warning::PlungeNotJudged`].
///
/// Validates all ops upfront before mutating `dex`, matching `stock_sim::simulate`.
/// Uses lazy slice flushing per section: since cutting only lowers `dex`, a
/// rapid already clear before pending cuts stays clear after them; only a rapid
/// that hits before flushing triggers a flush of prior cuts in the section and
/// a re-probe on the exact up-to-date grid.
///
/// Operates on column heights only (`Dexel` top array) and clears `dex.history`
/// as subtractions lower columns (does not run side-on `carry_history`).
/// Refuses any posed move (cutting moves and rapids alike) with [`crate::stock_sim::POSED_REFUSAL`].
/// A program that spends its column-scan budget names every later rapid
/// [`Warning::RapidNotJudged`]: not clean, and not a stock hit.
pub fn simulate_and_check_rapids(
    dex: &mut Dexel,
    sections: &[StockRapidSection<'_>],
    tol: f64,
    z_tol: f64,
) -> Result<Vec<(usize, Vec<Warning>)>, StockError> {
    Ok(spindle::check(dex, sections, tol, z_tol)?.warnings)
}

/// The rapid check plus the stopped-spindle hits (#7966).
pub fn simulate_stock_and_spindle(
    dex: &mut Dexel,
    sections: &[StockRapidSection<'_>],
    tol: f64,
    z_tol: f64,
) -> Result<RapidStockOut, StockError> {
    spindle::check(dex, sections, tol, z_tol)
}

fn first_non_upright(moves: &[Move]) -> Option<usize> {
    moves.iter().position(|m| {
        m.axis.is_some_and(|a| !(a[0] == 0.0 && a[1] == 0.0 && a[2].is_finite() && a[2] > 0.0))
    })
}

fn rapid_probe(dex: &Dexel, m: &Move, cutter: &Cutter, tol: f64, z_tol: f64, budget: &mut StationBudget) -> RapidProbe {
    if !(m.from.is_finite()
        && m.to.is_finite()
        && cutter.radius.is_finite()
        && cutter.radius > 0.0
        && dex.stock_z.is_finite()
        && dex.cell.is_finite()
        && dex.cell > 0.0
        && tol.is_finite()
        && tol >= 0.0
        && z_tol.is_finite()
        && z_tol >= 0.0)
    {
        return RapidProbe::Hit;
    }
    let d = (cutter.radius - tol.max(dex.cell * 0.25)).max(0.0);
    let rr = d + dex.cell * 0.5;
    let (dx, dy) = (m.to.x - m.from.x, m.to.y - m.from.y);
    if m.arc.is_none() && dx * dx + dy * dy <= z_tol * z_tol {
        if m.to.z >= m.from.z - z_tol || m.to.z >= dex.stock_z - z_tol {
            return RapidProbe::Clear;
        }
        return probe_disc(dex, Point2::new(m.to.x, m.to.y), m.to.z, d, rr, cutter, z_tol, budget);
    }

    let seg_tol = tol.min(dex.cell * 0.25).max(1e-4);
    let step = (d / 8.0).min(dex.cell).max(MIN_STEP);
    for (p0, p1) in m.segments3(seg_tol) {
        let z_lo = p0.z.min(p1.z);
        if z_lo >= dex.stock_z - z_tol {
            continue;
        }
        if window_clear(dex, p0.x.min(p1.x), p0.y.min(p1.y), p0.x.max(p1.x), p0.y.max(p1.y), rr, z_lo, z_tol) {
            continue;
        }
        let sdx = p1.x - p0.x;
        let sdy = p1.y - p0.y;
        let sdz = p1.z - p0.z;
        let len_3d = sdx.hypot(sdy).max(sdz.abs());
        if !len_3d.is_finite() {
            return RapidProbe::Hit;
        }
        let n = (len_3d / step).ceil();
        if n > MAX_STATIONS as f64 {
            return RapidProbe::NotJudged;
        }
        let n = (n as usize).max(1);
        for k in 0..=n {
            let t = k as f64 / n as f64;
            let z = p0.z + sdz * t;
            if z >= dex.stock_z - z_tol {
                continue;
            }
            let c = Point2::new(p0.x + sdx * t, p0.y + sdy * t);
            match probe_disc(dex, c, z, d, rr, cutter, z_tol, budget) {
                RapidProbe::Clear => {}
                other => return other,
            }
        }
    }
    RapidProbe::Clear
}

/// The tip is the low point (`Cutter::lift_at` is never negative). A
/// window whose columns all stand at or below `z` is clear, with no
/// per-column scan.
#[allow(clippy::too_many_arguments)] // the disc window, the rapid height and the tolerance
fn window_clear(dex: &Dexel, x0: f64, y0: f64, x1: f64, y1: f64, rr: f64, z: f64, z_tol: f64) -> bool {
    let cell = dex.cell;
    let lo = |v: f64, o: f64| ((v - rr - o) / cell).floor().max(0.0) as usize;
    let hi = |v: f64, o: f64, n: usize| ((v + rr - o) / cell).ceil().min(n as f64) as usize;
    let (max, non_finite) = dex.rect_top(lo(x0, dex.x0), hi(x1, dex.x0, dex.nx), lo(y0, dex.y0), hi(y1, dex.y0, dex.ny));
    !non_finite && z + z_tol >= max
}

#[allow(clippy::too_many_arguments)] // the station, the cutter and the program budget
fn probe_disc(
    dex: &Dexel,
    q: Point2,
    z: f64,
    d: f64,
    rr: f64,
    cutter: &Cutter,
    z_tol: f64,
    budget: &mut StationBudget,
) -> RapidProbe {
    if window_clear(dex, q.x, q.y, q.x, q.y, rr, z, z_tol) {
        return RapidProbe::Clear;
    }
    if budget.left == 0 {
        return RapidProbe::NotJudged;
    }
    budget.left -= 1;
    if disc_hits_dex(dex, q, z, d, cutter, z_tol) { RapidProbe::Hit } else { RapidProbe::Clear }
}

fn disc_hits_dex(dex: &Dexel, q: Point2, z: f64, d: f64, cutter: &Cutter, z_tol: f64) -> bool {
    if !(q.x.is_finite()
        && q.y.is_finite()
        && z.is_finite()
        && d.is_finite()
        && d >= 0.0
        && cutter.radius.is_finite()
        && cutter.radius > 0.0
        && dex.cell.is_finite()
        && dex.cell > 0.0)
    {
        return true;
    }
    let cell = dex.cell;
    let rr = d + cell * 0.5;
    let lo = |v: f64, o: f64| ((v - rr - o) / cell).floor().max(0.0) as usize;
    let hi = |v: f64, o: f64, n: usize| ((v + rr - o) / cell).ceil().min(n as f64) as usize;
    let (ix0, ix1) = (lo(q.x, dex.x0), hi(q.x, dex.x0, dex.nx));
    let (iy0, iy1) = (lo(q.y, dex.y0), hi(q.y, dex.y0, dex.ny));

    let hits_col = |top: f64, rho: f64| top.is_nan() || z + cutter.lift_at(rho) < top - z_tol;

    if let Some(k) = dex.col(q) {
        let c = dex.center(k % dex.nx, k / dex.nx);
        let dist = (c.x - q.x).hypot(c.y - q.y);
        let rho = if dist <= cutter.radius { dist } else { 0.0 };
        if hits_col(dex.top_at(k), rho) {
            return true;
        }
    }
    let d2 = d * d;
    for iy in iy0..iy1 {
        for ix in ix0..ix1 {
            let c = dex.center(ix, iy);
            let (ex, ey) = (c.x - q.x, c.y - q.y);
            let dist2 = ex * ex + ey * ey;
            if dist2 <= d2 && hits_col(dex.top_at(ix + iy * dex.nx), dist2.sqrt()) {
                return true;
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cl::MoveKind;
    use crate::geometry::Point3;
    use crate::stock_sim::POSED_REFUSAL;
    use crate::tools::ToolGeom;

    fn geom(radius: f64) -> ToolGeom {
        ToolGeom {
            radius,
            nose_radius: 0.0,
            flute_len: 25.0,
            shank_radius: radius,
            shank_len: 20.0,
            holder_radius: 10.0,
            holder_len: 30.0,
        }
    }

    fn flat_cutter(radius: f64) -> Cutter {
        Cutter::flat(&geom(radius))
    }

    fn run_one(dex: &mut Dexel, op: SimOp<'_>, cutter: Cutter) -> Result<Vec<(usize, Vec<Warning>)>, StockError> {
        simulate_and_check_rapids(dex, &[StockRapidSection { op, cutter, plunge: None, watch_spindle: false, continue_plunge: false }], 0.02, 1e-6)
    }

    #[test]
    fn vertical_down_into_uncut_stock_convicts_and_upward_retract_clears() {
        let mut dex = Dexel::block(-20.0, -20.0, 20.0, 20.0, 20.0, 0.25).expect("block");
        let moves = vec![
            Move::new(MoveKind::Rapid, Point3::new(0.0, 0.0, 25.0), Point3::new(0.0, 0.0, 12.0), None),
            Move::new(MoveKind::Feed, Point3::new(0.0, 0.0, 12.0), Point3::new(0.0, 0.0, 8.0), Some(300.0)),
            Move::new(MoveKind::Rapid, Point3::new(0.0, 0.0, 8.0), Point3::new(0.0, 0.0, 25.0), None),
        ];
        let op = SimOp { moves: &moves, radius: 2.0, ball: false, cone: None, corner: None };
        let res = run_one(&mut dex, op, flat_cutter(2.0)).expect("sim");
        assert_eq!(res, vec![(0, vec![Warning::RapidInStock { at: 0 }])]);
    }

    #[test]
    fn outside_cylinder_stock_is_air_and_inside_uncut_cylinder_convicts() {
        let mut dex = Dexel::from_shape(&crate::stock::StockShape::Cylinder { diameter: 20.0, height: 20.0 }, 0.25).expect("cyl");
        let moves = vec![
            Move::new(MoveKind::Rapid, Point3::new(-15.0, 0.0, 25.0), Point3::new(-15.0, 0.0, 10.0), None),
            Move::new(MoveKind::Rapid, Point3::new(-15.0, 0.0, 10.0), Point3::new(15.0, 0.0, 10.0), None),
        ];
        let op = SimOp { moves: &moves, radius: 2.0, ball: false, cone: None, corner: None };
        let res = run_one(&mut dex, op, flat_cutter(2.0)).expect("sim");
        assert_eq!(res, vec![(0, vec![Warning::RapidInStock { at: 1 }])]);
    }

    #[test]
    fn ball_nose_lift_clears_step_where_flat_cutter_hits() {
        let mut dex_flat = Dexel::block(-20.0, -20.0, 20.0, 20.0, 20.0, 0.25).expect("block");
        let mut dex_ball = dex_flat.clone();
        let moves = vec![
            Move::new(MoveKind::Rapid, Point3::new(0.0, -25.0, 25.0), Point3::new(0.0, -25.0, 10.0), None),
            Move::new(MoveKind::Feed, Point3::new(0.0, -25.0, 10.0), Point3::new(0.0, 25.0, 10.0), Some(300.0)),
            Move::new(MoveKind::Rapid, Point3::new(0.0, 25.0, 10.0), Point3::new(0.0, 25.0, 25.0), None),
            Move::new(MoveKind::Rapid, Point3::new(0.0, 0.0, 25.0), Point3::new(0.0, 0.0, 19.6), None),
        ];
        let ball = Cutter { corner_r: 4.0, ..flat_cutter(4.0) };
        let op = SimOp { moves: &moves, radius: 2.0, ball: false, cone: None, corner: None };
        assert_eq!(run_one(&mut dex_flat, op, flat_cutter(4.0)).expect("flat"), vec![(0, vec![Warning::RapidInStock { at: 3 }])]);
        let res_ball = run_one(&mut dex_ball, op, ball).expect("ball");
        assert!(res_ball.is_empty(), "ball lift clears the Z=20 rim at rho >= 2: {res_ball:?}");
    }

    #[test]
    fn self_cleared_ball_and_drill_passages_stay_clean_while_deeper_rapid_convicts() {
        let ball = Cutter { corner_r: 4.0, ..flat_cutter(4.0) };
        let mut dex = Dexel::block(-20.0, -20.0, 20.0, 20.0, 20.0, 0.25).expect("block");
        let ball_clear = vec![
            Move::new(MoveKind::Rapid, Point3::new(0.0, -25.0, 25.0), Point3::new(0.0, -25.0, 10.0), None),
            Move::new(MoveKind::Feed, Point3::new(0.0, -25.0, 10.0), Point3::new(0.0, 25.0, 10.0), Some(300.0)),
            Move::new(MoveKind::Rapid, Point3::new(0.0, 25.0, 10.0), Point3::new(0.0, 25.0, 10.1), None),
            Move::new(MoveKind::Rapid, Point3::new(0.0, 25.0, 10.1), Point3::new(0.0, -25.0, 10.1), None),
        ];
        let res = run_one(&mut dex, SimOp { moves: &ball_clear, radius: 4.0, ball: true, cone: None, corner: None }, ball).expect("ball");
        assert!(res.is_empty(), "ball rapid 0.1 mm above its own slot must stay clean: {res:?}");

        let drill = Cutter { tip_angle: 90.0, ..flat_cutter(5.0) };
        let drill_moves = |z_reenter: f64| {
            vec![
                Move::new(MoveKind::Rapid, Point3::new(0.2, 0.2, 25.0), Point3::new(0.2, 0.2, 20.5), None),
                Move::new(MoveKind::Feed, Point3::new(0.2, 0.2, 20.5), Point3::new(0.2, 0.2, 10.0), Some(200.0)),
                Move::new(MoveKind::Rapid, Point3::new(0.2, 0.2, 10.0), Point3::new(0.2, 0.2, 25.0), None),
                Move::new(MoveKind::Rapid, Point3::new(0.2, 0.2, 25.0), Point3::new(0.2, 0.2, z_reenter), None),
            ]
        };
        let mut dex_clear = Dexel::block(-20.0, -20.0, 20.0, 20.0, 20.0, 0.625).expect("block");
        let clear = drill_moves(10.2);
        let res_clear = run_one(&mut dex_clear, SimOp { moves: &clear, radius: 5.0, ball: false, cone: Some(1.0), corner: None }, drill).expect("clear");
        assert!(res_clear.is_empty(), "90-deg drill rapid 0.2 mm above its own bore must stay clean: {res_clear:?}");

        let mut dex_hit = Dexel::block(-20.0, -20.0, 20.0, 20.0, 20.0, 0.625).expect("block");
        let hit = drill_moves(9.8);
        let res_hit = run_one(&mut dex_hit, SimOp { moves: &hit, radius: 5.0, ball: false, cone: Some(1.0), corner: None }, drill).expect("hit");
        assert_eq!(res_hit, vec![(0, vec![Warning::RapidInStock { at: 3 }])]);
    }

    #[test]
    fn posed_rapid_is_refused_and_nan_cutter_fails_closed() {
        let mut dex = Dexel::block(-10.0, -10.0, 10.0, 10.0, 20.0, 0.5).expect("block");
        let mut posed = Move::new(MoveKind::Rapid, Point3::new(0.0, 0.0, 25.0), Point3::new(5.0, 0.0, 25.0), None);
        posed.axis = Some([1.0, 0.0, 0.0]);
        let err = run_one(&mut dex, SimOp { moves: &[posed], radius: 2.0, ball: false, cone: None, corner: None }, flat_cutter(2.0))
            .expect_err("posed rapid must be refused");
        assert!(err.to_string().contains(POSED_REFUSAL), "{err}");

        let bad_cutter = Cutter { radius: f64::NAN, ..flat_cutter(2.0) };
        let air_rapid = [Move::new(MoveKind::Rapid, Point3::new(0.0, 0.0, 30.0), Point3::new(5.0, 0.0, 30.0), None)];
        let res = run_one(&mut dex, SimOp { moves: &air_rapid, radius: 2.0, ball: false, cone: None, corner: None }, bad_cutter)
            .expect("nan cutter fails closed");
        assert_eq!(res, vec![(0, vec![Warning::RapidInStock { at: 0 }])]);
    }
}
