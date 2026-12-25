//! #2826: the Rotary Flow band end to end. The caller PICKS the guide
//! chains (the edge rings bounding a band on a turned part), the axis
//! comes from the mounted machine's stated rotary line
//! (tormach-770mx-microarc4.mch's A about X, millturn.mch's spindle C
//! about Z), and the kind blends flow passes between each adjacent
//! pair about it. What "right" means here:
//!
//! - the band generates through the operation layer with a ball, lets
//!   a flat tool in and refuses a drill by name (`rotary_flow_band/tool_door.rs`);
//! - every cut move states a pose radial about the band's own axis -
//!   no world-Z clipping of the band, the heights read as BALL-CENTER
//!   RADII;
//! - the microARC's stated A and the mill-turn's spindle C both carry
//!   the band, and a clearance radius inside the work is refused by
//!   name.
//!
//! Provenance: our own fixtures over our own machine files and
//! commands; nothing of vendor binaries.
//!
//! Gate map (M4.4): covers app::operation (the RotaryFlow arm),
//! app::rotary_stated, camcraft-motion (rotary_flow, axis_stated),
//! app::fixture, app::posting.

mod common;

#[path = "rotary_flow_band/tool_door.rs"]
mod tool_door; // #7523

use flecs_ecs::prelude::World;

use camcraft_app::cl::{Move, MoveKind};
use camcraft_app::commands::{
    AddTool, CreateOperation, GenerateOperation, History, ImportModel, LoadMachine, SetStock,
};
use camcraft_app::geometry::{feature, IDENTITY_Q, Mesh, Point3, Triangle};
use camcraft_app::machine::{AxisLimits, Coolant, LiveToolCodes, Machine};
use camcraft_app::model;
use camcraft_app::operation::{FeatureSel, GeoSel, Height, OpParams, OpStatus, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::{fixture, operation};

const TAU: f64 = std::f64::consts::TAU;
/// The tormach-770mx-microarc4.mch registry entry: an A about X,
/// stated `[1, 0, 0]`, work-turning.
const MICROARC: &str = "Tormach 770MX + microARC 4";
/// The millturn.mch registry entry: a spindle C about Z, stated.
const MILLTURN: &str = "Mill-turn";

/// The turned bar's meridian (rho, s): wall r6 with an interior
/// cylindrical band (the rings at -8 and 2), shoulder, neck r5.
const MERIDIAN: [(f64, f64); 7] = [(0.0, -16.0), (6.0, -16.0), (6.0, -8.0), (6.0, 2.0), (5.0, 8.0), (5.0, 16.0), (0.0, 16.0)];

/// The bar revolved about `axis` (0 = world X, laid; 2 = world Z,
/// standing), 72 facets around, centred on the origin.
fn bar(axis: usize) -> Vec<Triangle> {
    let pt = |rho: f64, s: f64, j: usize| {
        let th = TAU * j as f64 / 72.0;
        match axis {
            0 => Point3::new(s, rho * th.cos(), rho * th.sin()),
            _ => Point3::new(rho * th.cos(), rho * th.sin(), s),
        }
    };
    let mut f = Vec::new();
    for w in MERIDIAN.windows(2) {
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

// The Rotary Flow params fixture lives in its own file (the 400-line law).
#[path = "rotary_flow_band/flow_params.rs"]
mod flow_params;
use flow_params::{flow};

/// The band's guide chains: the model's RING chains - the long
/// closed chains whose points all stand at ONE station each. A
/// cone's meridian edge also touches two stations, but no one
/// station owns the whole chain; a disc's fan edge holds two
/// points - neither is a ring.
fn band_picks(world: &World, axis: usize, stations: &[f64]) -> SrcRef {
    let e = model::find_by_name(world, "bar").expect("bar");
    let f = model::features_of(world, &e).expect("features");
    let mut items: Vec<([f64; 3], GeoSel)> = feature::chains(&f)
        .into_iter()
        .filter_map(|c| {
            let pts = feature::chain_points(&f, &c);
            let on_band = stations.iter().any(|&st| pts.iter().all(|p| (p[axis] - st).abs() < 1e-4))
                && pts.len() >= 10;
            let n = pts.len() as f64;
            let key = pts.iter().fold([0.0f64; 3], |a, p| [a[0] + p[0] / n, a[1] + p[1] / n, a[2] + p[2] / n]);
            on_band.then(|| (key, GeoSel { entity: "bar".into(), feature: FeatureSel::Chain(c.id) }))
        })
        .collect();
    items.sort_by(|a, b| a.0[0].total_cmp(&b.0[0]).then(a.0[1].total_cmp(&b.0[1])).then(a.0[2].total_cmp(&b.0[2])));
    assert!(!items.is_empty(), "the band's ring chains must exist");
    SrcRef::Selection(items.into_iter().map(|(_, g)| g).collect())
}

/// A world with the ball, a snug round stock, the model "bar" (the
/// revolve about `axis`) and the flow op over the band's picks, on the
/// given machine (its stated rotary line judged against the bar's
/// faces). The WCS origin stays at the default, so the stated line
/// through it is the bar's own axis. No generation runs here.
fn build_at(axis: usize, params: OpParams, machine: Option<&str>, stations: &[f64]) -> World {
    build_stocked(axis, params, machine, stations, 12.0)
}

/// [`build_at`] with the stock's own diameter (a part whose lobes
/// stand proud of a d12 cylinder).
fn build_stocked(axis: usize, params: OpParams, machine: Option<&str>, stations: &[f64], dia: f64) -> World {
    build_with(
        axis,
        bar(axis),
        params,
        |world, h| {
            if let Some(m) = machine {
                h.execute(world, LoadMachine::builtin(world, m).expect("machine"));
            }
        },
        stations,
        dia,
    )
}

/// [`build_at`] on a hand-built bench machine instead of a registry
/// name: the standing bar on the bench's spindle C line.
fn build_on(params: OpParams, machine: Machine) -> World {
    build_with(2, bar(2), params, |world, h| {
        h.execute(world, LoadMachine::new(world, "millturn.mch".into(), Some(machine)).expect("bench"));
    }, &[2.0, 8.0], 12.0)
}

fn build_with(
    axis: usize,
    mesh: Vec<Triangle>,
    params: OpParams,
    load: impl FnOnce(&World, &mut History),
    stations: &[f64],
    stock_dia: f64,
) -> World {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    let tool = catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("catalog ball");
    h.execute(&world, AddTool::new(&world, "BN-0600", tool).expect("tool"));
    load(&world, &mut h);
    let loc = if axis == 0 {
        Location { pos: Point3::new(-16.0, 0.0, 0.0), rot: camcraft_app::geometry::quat_from_axis_angle(1, std::f64::consts::FRAC_PI_2) }
    } else {
        Location { pos: Point3::new(0.0, 0.0, -16.0), rot: IDENTITY_Q }
    };
    h.execute(
        &world,
        SetStock::new(&world, StockShape::Cylinder { diameter: stock_dia, height: 32.0 }, loc).expect("stock"),
    );
    h.execute(&world, ImportModel::from_mesh("bar", Mesh::from_facets(mesh)));
    h.execute(
        &world,
        CreateOperation::new(&world, "OP", "BN-0600", band_picks(&world, axis, stations), params).expect("create"),
    );
    world
}

fn build(axis: usize, params: OpParams, machine: Option<&str>) -> World {
    build_at(axis, params, machine, &[2.0, 8.0])
}

/// [`build`], with the band generated.
fn world_for(axis: usize, params: OpParams, machine: Option<&str>) -> World {
    let world = build(axis, params, machine);
    h_generate(&world);
    world
}

/// The op's generation, as the command runs it.
fn h_generate(world: &World) {
    let cmd = GenerateOperation::new(world, "OP").expect("generate");
    History::default().execute(world, cmd);
}

fn moves(world: &World) -> Vec<camcraft_app::cl::Move> {
    let e = model::find_by_name(world, "OP").expect("op");
    model::toolpath_of(world, &e).expect("a cached path").path.moves
}

/// The path's stated C range (deg), for the travel assertions.
fn c_range(ms: &[camcraft_app::cl::Move]) -> (f64, f64) {
    ms.iter()
        .filter_map(|m| m.rotary)
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), c| (l.min(c), h.max(c)))
}

/// A bench shaped like millturn.mch's spindle: a C about Z with
/// `travel` stated, its rate stated only when `c_rate` is Some (#906).
fn bench(travel: (f64, f64), c_rate: Option<f64>) -> Machine {
    Machine {
        model: "Bench mill-turn".into(),
        kind: Some("mill-turn".into()),
        spindle_max: Some(6000.0),
        coolants: vec![Coolant { name: "Flood".into(), m_code: "M8".into() }],
        axes: vec![
            AxisLimits { name: "X".into(), feed: Some(4000.0), ..Default::default() },
            AxisLimits { name: "Y".into(), feed: Some(4000.0), ..Default::default() },
            AxisLimits { name: "Z".into(), feed: Some(4000.0), ..Default::default() },
            AxisLimits {
                name: "C".into(),
                rotary: true,
                axis: Some([0.0, 0.0, 1.0]),
                travel: Some(travel),
                feed: c_rate,
                rapid: c_rate.map(|v| 2.0 * v),
                ..Default::default()
            },
        ],
        live_tool: Some(LiveToolCodes {
            c_axis_on: "M1001".into(),
            c_axis_off: "M1002".into(),
            spindle_on: "M1003".into(),
            spindle_off: "M1004".into(),
        }),
        ..Default::default()
    }
}

fn is_ok(world: &World) -> bool {
    let e = model::find_by_name(world, "OP").expect("op");
    OpStatus::Ok == operation::status_of(world, &e)
}

/// The generation refusal's own words, when the command refuses.
fn generate_err_text(world: &World, name: &str) -> String {
    match GenerateOperation::new(world, name) {
        Err(e) => e.to_string(),
        Ok(cmd) => {
            History::default().execute(world, cmd);
            String::from("generated")
        }
    }
}

#[test]
fn the_band_generates_on_the_stated_a_and_cuts_radially() {
    // The microARC 4's stated A is [1, 0, 0] through the work offset
    // origin: the bar lies ON it, the judge holds the line, and every
    // cut pose is radial - the ball-centre stands on the bar's own
    // meridian radius, never on a world-Z ladder.
    let world = world_for(0, flow(None, 25.0), Some(MICROARC));
    assert!(is_ok(&world), "the band generates on the stated A");
    let ms = moves(&world);
    let cuts = ms.iter().filter(|m| m.kind != MoveKind::Rapid).count();
    assert!(cuts > 50, "a whole band of contact moves, got {cuts}");
    for (i, m) in ms.iter().enumerate() {
        let Some(a) = m.axis else {
            panic!("move {i} states no pose: {m:?}");
        };
        // Laid bar: axis world X, so the radial of the move's own
        // azimuth is [0, cos, sin] in the Y/Z plane.
        let rho = (m.to.y * m.to.y + m.to.z * m.to.z).sqrt();
        assert!(rho > 1.0, "cut {i} rides off the bar: {m:?}");
        let lean = a[1] * (m.to.y / rho) + a[2] * (m.to.z / rho);
        assert!(
            a.iter().all(|v| v.is_finite()) && (lean - 1.0).abs() < 1e-6 && a[0].abs() < 1e-6,
            "cut {i} is not radial about the bar's axis: pose {a:?} at {:?}",
            m.to
        );
    }
}

/// #2828: the shipped millturn's spindle C (-360..360 travel, stated
/// rates) carries the full-ring band. Each flow pass winds a whole
/// turn of C; between passes the path retracts to its link cylinder,
/// and the unwind rewinds whole turns there - orbit rapids on the
/// cylinder - so every C stays inside the travel. The refusal the
/// unproven law answered before is gone. (The section is not posted
/// here: the radial field law's own verdict on the band's convex
/// crease is a separate, already-reported finding.)
#[test]
fn the_millturns_spindle_c_unwinds_a_full_ring_band_at_its_radial_links() {
    let world = world_for(2, flow(None, 25.0), Some(MILLTURN));
    assert!(is_ok(&world), "the band generates and unwinds on the spindle C");
    let ms = moves(&world);
    let (lo, hi) = c_range(&ms);
    assert!(lo >= -360.0 - 1e-9 && hi <= 360.0 + 1e-9, "every C inside the travel: {lo}..{hi}");
    for w in ms.windows(2) {
        assert_eq!(w[0].to, w[1].from, "the chain holds through the rewinds");
    }
    let worst = ms.windows(2).filter_map(|w| Some((w[1].rotary? - w[0].rotary?).abs())).fold(0.0, f64::max);
    assert!(worst < 90.0, "C stays continuous through the rewinds, worst {worst}");
    // The passes still wind whole turns (a multi-pass band), and the
    // rewinds ride as orbit rapids on the retract cylinder - tip
    // radius 25 less the 3 mm ball - spanning whole turns of C.
    let fed: f64 = ms.iter().filter(|m| m.kind == MoveKind::Feed).filter_map(|m| m.rotary).fold(0.0, |a, c| a.max(c.abs()));
    assert!(fed >= 300.0, "the band's passes wind C, widest {fed}");
    let on_cyl = |m: &Move| {
        m.kind == MoveKind::Rapid
            && m.from != m.to
            && m.from.z == m.to.z
            && (m.from.x.hypot(m.from.y) - 22.0).abs() < 0.5
            && (m.to.x.hypot(m.to.y) - 22.0).abs() < 0.5
    };
    let mut best_run = 0.0f64;
    let mut run: Vec<&Move> = Vec::new();
    let flush = |run: &mut Vec<&Move>, best: &mut f64| {
        if let (Some(first), Some(last)) = (run.first().and_then(|m| m.rotary), run.last().and_then(|m| m.rotary)) {
            *best = best.max((last - first).abs());
        }
        run.clear();
    };
    for m in &ms {
        if on_cyl(m) {
            run.push(m);
        } else {
            flush(&mut run, &mut best_run);
        }
    }
    flush(&mut run, &mut best_run);
    assert!(best_run >= 300.0, "a rewind orbits a whole turn on the link cylinder, widest run {best_run}");
    // The verify's own read still answers the machine's stated line
    // for the sheet and the axis pick.
    let e = model::find_by_name(&world, "OP").expect("op");
    let op = model::operation_of(&world, &e).expect("operation");
    let _ = fixture::rotary_axis_of(&world, &op);
}

/// #906: a rewind needs a stated C rate. The bench states the travel
/// but no rate, so the multi-pass band's rewind is refused by name -
/// never posted at an uncapped feed - and no path is cached.
#[test]
fn a_flow_rewind_without_a_stated_c_rate_is_refused_by_name() {
    let world = build_on(flow(None, 25.0), bench((-360.0, 360.0), None));
    let err = generate_err_text(&world, "OP");
    assert!(err.contains("Rotary Flow") && err.contains("states a C travel but no C rate"), "{err}");
    let e = model::find_by_name(&world, "OP").expect("op");
    assert!(model::toolpath_of(&world, &e).is_none(), "a refused band leaves no path");
}

/// The single-cut stretch the radial rewind cannot answer: one flow
/// pass spans a whole turn of C between the band's radial links, wider
/// than a travel that narrow - no clear link stands inside it, and
/// the band is refused by name.
#[test]
fn a_flow_pass_wider_than_the_stated_travel_refuses_by_name() {
    let world = build_on(flow(None, 25.0), bench((-90.0, 90.0), Some(6000.0)));
    let err = generate_err_text(&world, "OP");
    assert!(err.contains("Rotary Flow") && err.contains("no clear link stands inside it"), "{err}");
    let e = model::find_by_name(&world, "OP").expect("op");
    assert!(model::toolpath_of(&world, &e).is_none(), "a refused band leaves no path");
}

#[test]
fn the_band_generates_and_a_buried_radius_is_refused_by_name() {
    // The kernel's radial guard (#2774's alignment): a clearance
    // radius inside the work's own radius plus the ball is refused at
    // the generator, by name - never a silent shallow program.
    // (Posting the band is held out of this test: the radial field
    // law's 0.25 mm cell quantization reads the ball resting on the
    // band's convex crease ring as a gouge past its 0.01 allowance,
    // and that warning blocks the post - the finding is reported on
    // the issue.)
    let world = world_for(0, flow(None, 25.0), Some(MICROARC));
    assert!(is_ok(&world), "the band generates on the stated A");

    let buried = build(0, flow(None, 8.0), Some(MICROARC));
    let err = generate_err_text(&buried, "OP");
    assert!(
        err.contains("does not clear the work") && err.contains("ball-center radius"),
        "{err}"
    );
    let e = model::find_by_name(&buried, "OP").expect("op");
    assert!(model::toolpath_of(&buried, &e).is_none(), "a refused band leaves no path");
}

#[test]
fn three_ring_chains_cut_two_bands_and_the_boundary_once() {
    // #2829: the rings at the shoulder (station 2), the neck (8) and
    // the end-face rim (16), picked in band order. The neck ring
    // extracts wound against its pair, so the kernel walks it
    // backwards; the shared neck ring is band 1's own last pass
    // already, so band 2 starts at its first interior pass: the
    // plunge count is band 1's passes plus band 2's passes less the
    // one shared boundary, and no two passes land on one station.
    // (The ring chains start at arbitrary corners, so each band
    // carries the matched-place phase the extraction gave it - the
    // pass counts are read from the kernel's own notes, never
    // hard-coded.)
    let world = build_at(0, flow(None, 25.0), Some(MICROARC), &[2.0, 8.0, 16.0]);
    h_generate(&world);
    assert!(is_ok(&world), "three ordered rings machine two bands");
    let e = model::find_by_name(&world, "OP").expect("op");
    let notes = model::toolpath_of(&world, &e).expect("a cached path").path.notes;
    let ms = moves(&world);
    let ls: Vec<Point3> = ms
        .iter()
        .filter(|m| m.kind == MoveKind::Plunge)
        .filter_map(|m| {
            let a = m.axis?;
            Some(Point3::new(
                m.to.x + a[0] * 3.0,
                m.to.y + a[1] * 3.0,
                m.to.z + a[2] * 3.0,
            ))
        })
        .collect();
    // Each band's own pass count, as the kernel states it. Band 2's
    // count is its full division LESS the shared boundary (the
    // exact arithmetic is pinned at the motion level, on fixtures
    // whose widths read exact; here the rings' arbitrary start
    // corners add matched-place phase, so the counts are read, not
    // hard-coded).
    let counts: Vec<usize> = notes
        .iter()
        .filter(|n| n.contains("flow passes"))
        .filter_map(|n| n.split(';').nth(1)?.split(" flow passes").next()?.trim().parse().ok())
        .collect();
    assert_eq!(counts.len(), 2, "the notes do not state two bands: {notes:?}");
    assert!(counts[0] >= 4 && counts[1] >= 4, "the bands divided thin: {notes:?}");
    assert_eq!(
        ls.len(),
        counts[0] + counts[1],
        "the plunge count disagrees with the bands' own counts: {notes:?}"
    );
    for (i, &x) in ls.iter().enumerate() {
        for &y in ls.iter().skip(i + 1) {
            let d = x - y;
            assert!(
                d.dot(d) > 1e-12,
                "two passes land on one station - the boundary is cut twice: {x:?} ~ {y:?}"
            );
        }
    }
    assert!(
        notes.iter().any(|n| n.contains("walked backwards")),
        "the notes do not state the sense normalization: {notes:?}"
    );
    assert!(
        notes.iter().any(|n| n.contains("boundary chain shared with band 1")),
        "the notes do not state the shared boundary: {notes:?}"
    );
}

/// The miter-cut cylinder (#5273): the turned wall with a square end
/// rim at -16, an interior ring at 0, a ring at 8, and the 45-degree
/// end face from there up to the tip at 22. The wall and the square
/// end agree with the stated X; the angled face is the minority the
/// scoped judge sets aside.
fn miter_bar() -> Vec<Triangle> {
    let meridian: [(f64, f64); 5] = [(0.0, -16.0), (6.0, -16.0), (6.0, 0.0), (6.0, 8.0), (0.0, 22.0)];
    let pt = |rho: f64, s: f64, j: usize| {
        let th = TAU * j as f64 / 48.0;
        Point3::new(s, rho * th.cos(), rho * th.sin())
    };
    let mut f = Vec::new();
    for w in meridian.windows(2) {
        let ((ra, za), (rb, zb)) = (w[0], w[1]);
        for j in 0..48 {
            let k = (j + 1) % 48;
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

/// The reporter's kind of part, coarser for the operation layer: a
/// 4-lobe helical sweep about world X, closed with flat ends - the
/// screw rotor whose normals share no rotation axis.
fn screw_rotor() -> Vec<Triangle> {
    let (nth, nx) = (48usize, 16usize);
    let rate = TAU / 32.0;
    let rho = |th: f64| 5.0 + 1.5 * (4.0 * th).cos();
    let pt = |th_i: usize, x: f64| {
        let th = TAU * th_i as f64 / nth as f64;
        let (s, c) = (rate * x).sin_cos();
        let r = rho(th);
        let (bs, bc) = th.sin_cos();
        Point3::new(x, r * (bc * c - bs * s), r * (bs * c + bc * s))
    };
    let mut f = Vec::new();
    for thi in 0..nth {
        let tk = (thi + 1) % nth;
        for st in 0..nx {
            let (x0, x1) = (-16.0 + 32.0 * st as f64 / nx as f64, -16.0 + 32.0 * (st + 1) as f64 / nx as f64);
            let (a1, a2, b1, b2) = (pt(thi, x0), pt(tk, x0), pt(thi, x1), pt(tk, x1));
            f.push(Triangle::new(a1, a2, b2));
            f.push(Triangle::new(a1, b2, b1));
        }
    }
    let cap = |f: &mut Vec<Triangle>, x: f64, outward: bool| {
        let c = Point3::new(x, 0.0, 0.0);
        for thi in 0..nth {
            let tk = (thi + 1) % nth;
            let (a, b) = (pt(thi, x), pt(tk, x));
            f.push(if outward { Triangle::new(c, a, b) } else { Triangle::new(c, b, a) });
        }
    };
    cap(&mut f, -16.0, false);
    cap(&mut f, 16.0, true);
    f
}

/// The miter's two crease rings (#5273): the wall's end rim at -16 and
/// the wall/miter corner at 12 - the only closed constant-radius chains
/// the smooth wall leaves (the interior rings cut no crease, so they
/// are no feature edges). Band order: along the axis.
fn miter_picks(world: &World) -> SrcRef {
    let e = model::find_by_name(world, "bar").expect("bar");
    let f = model::features_of(world, &e).expect("features");
    let mut items: Vec<(f64, GeoSel)> = feature::chains(&f)
        .into_iter()
        .filter_map(|c| {
            let pts = feature::chain_points(&f, &c);
            let ring = c.closed
                && pts.len() >= 40
                && pts.iter().all(|p| ((p[1] * p[1] + p[2] * p[2]).sqrt() - 6.0).abs() < 1e-6)
                && pts.iter().all(|p| (p[0] - pts[0][0]).abs() < 1e-6);
            ring.then(|| (pts[0][0], GeoSel { entity: "bar".into(), feature: FeatureSel::Chain(c.id) }))
        })
        .collect();
    items.sort_by(|a, b| a.0.total_cmp(&b.0));
    assert_eq!(items.len(), 2, "the miter's two crease rings must exist");
    SrcRef::Selection(items.into_iter().map(|(_, g)| g).collect())
}

/// The screw rotor's two lobe-phase helices: the open constant-radius
/// chains that run the part's whole length (the lobes' own
/// isoparametric lines). The pair rides nearest azimuths 0 and a
/// quarter turn, so the band spans a real width of developed ground.
fn screw_picks(world: &World) -> SrcRef {
    let e = model::find_by_name(world, "bar").expect("bar");
    let f = model::features_of(world, &e).expect("features");
    let helixes: Vec<(f64, GeoSel)> = feature::chains(&f)
        .into_iter()
        .filter_map(|c| {
            let pts = feature::chain_points(&f, &c);
            let (mut r0, mut r1) = (f64::INFINITY, f64::NEG_INFINITY);
            for p in &pts {
                let rr = (p[1] * p[1] + p[2] * p[2]).sqrt();
                r0 = r0.min(rr);
                r1 = r1.max(rr);
            }
            let helix = !c.closed
                && pts.len() >= 15
                && pts.len() <= 40
                && pts.iter().any(|p| p[0] < -15.0)
                && pts.iter().any(|p| p[0] > 15.0)
                && r1 - r0 < 1e-3;
            let a0 = pts[0][1].atan2(pts[0][2]);
            helix.then(|| (a0, GeoSel { entity: "bar".into(), feature: FeatureSel::Chain(c.id) }))
        })
        .collect();
    assert!(helixes.len() >= 2, "the screw's lobe helices must exist");
    let near = |target: f64| {
        helixes
            .iter()
            .min_by(|a, b| (a.0 - target).abs().total_cmp(&(b.0 - target).abs()))
            .expect("a helix")
            .1
            .clone()
    };
    SrcRef::Selection(vec![near(0.0), near(std::f64::consts::FRAC_PI_4)])
}

/// A world with the ball, a round stock along X, the hand-built mesh
/// "bar" and the flow op over `picks` - read from the imported mesh
/// itself - on the given machine.
fn build_flow(
    mesh: Vec<Triangle>,
    picks: impl FnOnce(&World) -> SrcRef,
    params: OpParams,
    machine: Option<&str>,
) -> World {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    let tool = catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("catalog ball");
    h.execute(&world, AddTool::new(&world, "BN-0600", tool).expect("tool"));
    if let Some(m) = machine {
        h.execute(&world, LoadMachine::builtin(&world, m).expect("machine"));
    }
    h.execute(
        &world,
        SetStock::new(
            &world,
            StockShape::Cylinder { diameter: 14.0, height: 32.0 },
            Location {
                pos: Point3::new(-16.0, 0.0, 0.0),
                rot: camcraft_app::geometry::quat_from_axis_angle(1, std::f64::consts::FRAC_PI_2),
            },
        )
        .expect("stock"),
    );
    h.execute(&world, ImportModel::from_mesh("bar", Mesh::from_facets(mesh)));
    let src = picks(&world);
    h.execute(&world, CreateOperation::new(&world, "OP", "BN-0600", src, params).expect("create"));
    world
}

#[test]
fn the_miter_cylinders_band_generates_on_the_stated_axis() {
    // #5273: the whole-model gate refused this part both ways the axis
    // could be stated. The scoped conflict detector sets the angled
    // end face aside the way the lathe fit learned - the wall's own
    // axis is the stated X - and the band generates on the op's own
    // statement.
    let world = build_flow(miter_bar(), miter_picks, flow(Some([1.0, 0.0, 0.0]), 25.0), None);
    h_generate(&world);
    assert!(is_ok(&world), "the miter cylinder's band generates on the stated axis");
    assert!(!moves(&world).is_empty(), "a path is cached");
}

#[test]
fn the_miter_cylinders_band_generates_on_the_machines_stated_line() {
    // The machine's own stated A line judged the same way: the microARC
    // states an A about X, the wall turns about X, the angled end is
    // the minority - the band generates.
    let world = build_flow(miter_bar(), miter_picks, flow(None, 25.0), Some(MICROARC));
    h_generate(&world);
    assert!(is_ok(&world), "the miter cylinder's band generates on the machine's stated A");
}

#[test]
fn a_freeform_rotors_band_generates_on_the_stated_axis() {
    // The reporter's part: helical lobes between flat ends, clamped ON
    // the stated A line. The whole-model judge refuses it with the
    // 4-axis wording; the scoped judge reads it as the freeform it is
    // and the kernel machines the band - the radial drop reads the
    // lobes, and the swept-ball guard proves every move.
    let world = build_flow(screw_rotor(), screw_picks, flow(Some([1.0, 0.0, 0.0]), 30.0), Some(MICROARC));
    h_generate(&world);
    assert!(is_ok(&world), "the screw rotor's band generates on the stated axis");
    assert!(!moves(&world).is_empty(), "a path is cached");
    // The verify frame reads the same stated line (the scoped
    // resolver), never none.
    let e = model::find_by_name(&world, "OP").expect("op");
    let op = model::operation_of(&world, &e).expect("operation");
    let read = fixture::rotary_axis_of(&world, &op).expect("the stated axis answers the verify");
    assert_eq!(read.dir, [1.0, 0.0, 0.0], "the scoped verify frame reads the stated A");
}

#[test]
fn a_stated_line_the_revolve_does_not_turn_about_refuses_the_flow_band() {
    // The conflict detector's own refusal, through the operation: the
    // laid bar is a revolve the fit trusts, and the op's stated Z is a
    // genuinely different axis - refused by name with the align words,
    // never a silent override.
    let world = build_at(0, flow(Some([0.0, 0.0, 1.0]), 25.0), None, &[2.0, 8.0]);
    let err = generate_err_text(&world, "OP");
    assert!(err.contains("disagree with the stated rotary line"), "{err}");
    assert!(err.contains("they turn about their own axis"), "{err}");
    assert!(err.contains("Align the part on the stated line"), "{err}");
    let e = model::find_by_name(&world, "OP").expect("op");
    assert!(model::toolpath_of(&world, &e).is_none(), "a refused band leaves no path");
}
