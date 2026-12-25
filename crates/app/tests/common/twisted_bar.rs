//! The Rotary Guided suite's twisted bar (#6462): a hexagonal bar
//! whose cross-section turns along its axis by a stated twist
//! `phi(s)`, so its six corner creases are helical feature chains -
//! the guides the tests pick. `hand_change` turns one way, stops at
//! the middle and turns back (a left-hand helix that becomes a right-
//! hand one); `screw` turns at one rate end to end. The bar lies on
//! world X (`axis` 0) or stands on world Z (`axis` 2), centred on the
//! origin. Provenance: our own fixture; an elementary ruled twist.

use flecs_ecs::prelude::World;

use camcraft_app::commands::{
    AddTool, CreateOperation, CreateSetup, History, ImportModel, LoadMachine, SetSetupWcsFromPivot, SetStock,
};
use camcraft_app::geometry::{feature, quat_from_axis_angle, Mesh, Point3, Triangle, IDENTITY_Q};
use camcraft_app::model;
use camcraft_app::operation::{FeatureSel, GeoSel, Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;

const TAU: f64 = std::f64::consts::TAU;
/// Half the bar's length.
pub const HALF_L: f64 = 16.0;
/// The hexagon's corner radius.
pub const CORNER_R: f64 = 6.0;
/// The axial step between the twist's stations. At the screw's twist
/// a coarser row warps each strip's quad out of plane enough to fold
/// it along its diagonal, a crease the true flat does not have.
const STEP: f64 = 0.25;
/// The strips each flat is cut into across, for the same reason.
const STRIPS: usize = 8;

/// The hand-change twist: `phi'(s) = 0.08 * s / 16` rad/mm - a left-
/// hand helix on one half, a right-hand one on the other, straight
/// along the axis at s = 0.
pub fn hand_change(s: f64) -> f64 {
    0.08 * s * s / (2.0 * HALF_L)
}

/// The screw twist: 0.24 rad/mm end to end (a lead of about 26 mm,
/// some 440 degrees over the bar).
pub fn screw(s: f64) -> f64 {
    0.24 * s
}

/// The point at station `s`, azimuth `th`, radius `r` about the axis.
fn at(axis: usize, s: f64, th: f64, r: f64) -> Point3 {
    let (a, b) = (r * th.cos(), r * th.sin());
    // The standing frame (a, b, s); laid on X it is the cyclic turn
    // (s, a, b), which keeps the facets' winding outward.
    if axis == 0 { Point3::new(s, a, b) } else { Point3::new(a, b, s) }
}

/// The twisted hexagonal bar's facets, wound outward: each flat is
/// the ruled line between two corners, cut into [`STRIPS`] strips
/// across and rows every [`STEP`] along, so the facets follow the
/// twisted flat (warp per quad about 0.03 mm at the screw's twist).
pub fn bar(axis: usize, phi: fn(f64) -> f64) -> Vec<Triangle> {
    let n = (2.0 * HALF_L / STEP).round() as usize;
    let s_of = |i: usize| -HALF_L + 2.0 * HALF_L * i as f64 / n as f64;
    let p = |i: usize, j: usize| {
        let (k, u, s) = ((j / STRIPS) % 6, (j % STRIPS) as f64 / STRIPS as f64, s_of(i));
        let th = phi(s) + TAU * k as f64 / 6.0;
        let (a, b) = (at(axis, s, th, CORNER_R), at(axis, s, th + TAU / 6.0, CORNER_R));
        Point3::new(a.x + (b.x - a.x) * u, a.y + (b.y - a.y) * u, a.z + (b.z - a.z) * u)
    };
    let around = 6 * STRIPS;
    let mut f = Vec::new();
    for i in 0..n {
        for j in 0..around {
            let (a, b, c, d) = (p(i, j), p(i, j + 1), p(i + 1, j + 1), p(i + 1, j));
            f.push(Triangle::new(a, b, c));
            f.push(Triangle::new(a, c, d));
        }
    }
    let (lo, hi) = (at(axis, -HALF_L, 0.0, 0.0), at(axis, HALF_L, 0.0, 0.0));
    for j in 0..around {
        f.push(Triangle::new(lo, p(0, j + 1), p(0, j)));
        f.push(Triangle::new(hi, p(n, j), p(n, j + 1)));
    }
    f
}

/// The azimuth of `q` about the bar's axis and its station.
fn station_azimuth(axis: usize, q: [f64; 3]) -> (f64, f64) {
    if axis == 0 { (q[0], q[2].atan2(q[1])) } else { (q[2], q[1].atan2(q[0])) }
}

/// The picks of the bar's corner `k` (0..6): every feature chain whose
/// points all stand on that corner's helix. The guide may come as
/// several chains end to end; the op joins them into one guide.
pub fn corner_picks(world: &World, axis: usize, phi: fn(f64) -> f64, k: usize) -> Vec<GeoSel> {
    let e = model::find_by_name(world, "bar").expect("bar");
    let f = model::features_of(world, &e).expect("features");
    let want = TAU * k as f64 / 6.0;
    let on = |q: &[f64; 3]| {
        let (s, az) = station_azimuth(axis, *q);
        let d = (az - phi(s) - want).rem_euclid(TAU);
        let r = if axis == 0 { q[1].hypot(q[2]) } else { q[0].hypot(q[1]) };
        (d.min(TAU - d) < 1e-6) && (r - CORNER_R).abs() < 1e-6
    };
    let picks: Vec<GeoSel> = feature::chains(&f)
        .into_iter()
        .filter(|c| {
            let pts = feature::chain_points(&f, c);
            pts.len() >= 2 && pts.iter().all(on)
        })
        .map(|c| GeoSel { entity: "bar".into(), feature: FeatureSel::Chain(c.id) })
        .collect();
    assert!(!picks.is_empty(), "corner {k} must stand as feature chains");
    picks
}

/// Rotary Guided's numbers for the suite: a 2 mm stepover, 0.1 mm
/// tolerance, the clearance cylinder at radius 25.
pub fn guided(lead_deg: f64, window: Option<[f64; 2]>) -> OpParams {
    OpParams::RotaryGuided {
        tolerance: 0.1,
        stepover: Some(2.0),
        clearance_z: Height::fixed(25.0),
        retract_z: Some(Height::fixed(12.0)),
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        lateral_shift: 0.0,
        axial_window: window,
        lead_deg,
        lag_deg: 0.0,
        max_tilt_deg: 60.0,
        pass_lead: camcraft_app::multiaxis::RotaryLead::None,
        stated_axis: None,
        stock_to_leave: 0.0,
        stepdown: None,
        max_passes: None,
    }
}

/// A world with the BN-0600 ball, a d12.4 round stock over the bar,
/// the bar itself (`phi` about `axis`) and the op "OP" over corner 0's
/// picks; `load` mounts the machine. Nothing is generated.
pub fn world(axis: usize, phi: fn(f64) -> f64, params: OpParams, load: impl FnOnce(&World, &mut History)) -> World {
    world_with("BN-0600", axis, phi, params, load)
}

/// [`world`] with the catalog ball `ball` in place of the BN-0600.
pub fn world_with(ball: &str, axis: usize, phi: fn(f64) -> f64, params: OpParams, load: impl FnOnce(&World, &mut History)) -> World {
    let tool = catalog().into_iter().find(|(n, _)| *n == ball).map(|(_, t)| t).expect("catalog ball");
    world_with_tool(ball, tool, axis, phi, params, load)
}

/// [`world_with`] with the tool `tool` under the name `ball`.
pub fn world_with_tool(ball: &str, tool: camcraft_app::tools::Tool, axis: usize, phi: fn(f64) -> f64, params: OpParams, load: impl FnOnce(&World, &mut History)) -> World {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, AddTool::new(&world, ball, tool).expect("tool"));
    load(&world, &mut h);
    let loc = if axis == 0 {
        Location { pos: Point3::new(-HALF_L, 0.0, 0.0), rot: quat_from_axis_angle(1, std::f64::consts::FRAC_PI_2) }
    } else {
        Location { pos: Point3::new(0.0, 0.0, -HALF_L), rot: IDENTITY_Q }
    };
    let stock = SetStock::new(&world, StockShape::Cylinder { diameter: 12.4, height: 2.0 * HALF_L }, loc);
    h.execute(&world, stock.expect("stock"));
    h.execute(&world, ImportModel::from_mesh("bar", Mesh::from_facets(bar(axis, phi))));
    let src = SrcRef::Selection(corner_picks(&world, axis, phi, 0));
    h.execute(&world, CreateOperation::new(&world, "OP", ball, src, params).expect("create"));
    world
}

/// [`world`] on a registry machine.
pub fn world_on(axis: usize, phi: fn(f64) -> f64, params: OpParams, machine: &str) -> World {
    world(axis, phi, params, |w, h| h.execute(w, LoadMachine::builtin(w, machine).expect("machine")))
}

/// States where the WCS origin stands from the rotary pivot (#5455)
/// before a post, for the bar on world X (`axis` 0): the bar turns
/// about its own axis, the X axis through the origin, so the figure is
/// the WCS origin less its foot on that line, `[0, y, z]` (`[0, 0, 0]`
/// when the origin is on the line). A document with no setup gets
/// "Setup1", which adopts the stock and G54.
pub fn state_pivot(world: &World) {
    let mut h = History::default();
    h.execute(world, CreateSetup::new(world, None, None).expect("setup"));
    let (_, wcs) = camcraft_app::posting::wcs_context(world, Some("Setup1"));
    h.execute(world, SetSetupWcsFromPivot::new(world, "Setup1", Some([0.0, wcs[1], wcs[2]])).expect("pivot"));
}
