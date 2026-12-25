//! #7511: which earlier operations Rotary Flow's stepdown reads as cut,
//! through the document (the reworked pins of the pre-review of #8038).
//! The fixture is `rotary_flow_prior_cuts.rs`'s: the laid bar in its
//! blank, ROUGH ahead of the stepdown OP. Pinned:
//! - a real Rotary Offset ahead (stock to leave 0.5 and 0) is read, and
//!   no point of stock that the stepdown cuts alone is left standing;
//! - a Contour compensated in the control and an indexable end mill are
//!   not read; what a post that smooths or blends writes, and probes that
//!   set a work offset, are pinned in `rotary_flow_prior_reads/posted.rs`;
//! - the stepdown is Stale after an end mill's corner is edited and ROUGH
//!   is generated again to the same path, and after ROUGH's poses or C
//!   angles change on the same tips.
//!
//! Gate map (#7511): covers app::rest, app::operation, motion::multiaxis.
//!
//! Provenance: our own fixtures and engines; the independent stock check is
//! the pre-review's probe of #8038. No vendor material.

mod common;

use camcraft_app::cl::{Move, MoveKind};
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, ReshapeTool, SetStock};
use camcraft_app::geometry::{cube, quat_from_axis_angle, Mesh, Point3};
use camcraft_app::links::{Approach, Compensation, Links};
use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::model;
use camcraft_app::operation::{self, Height, OpParams, OpStatus, SrcRef, Tilt};
use camcraft_app::schema::{Location, Toolpath};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{catalog, Tool, ToolKind};
use common::rotary_bar::{band_picks, laid_at, params, Kind};
use flecs_ecs::prelude::World;

fn end_mill(d: f64) -> Tool {
    let fits = |t: &Tool| t.kind == ToolKind::EndMill && (t.diameter - d).abs() < 1e-9;
    catalog().into_iter().map(|(_, t)| t).find(fits).expect("a catalog end mill")
}

fn ball() -> Tool {
    catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("catalog ball")
}

fn face(side: bool) -> OpParams {
    OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        tilt: side.then_some(Tilt { basis_version: 1, a_deg: 90.0, b_deg: 0.0, origin: [0.0; 3] }),
        blend_turns: false,
        blend_radius: None,
        stepover: 4.0,
        clearance_z: Height::fixed(30.0),
        cut_z: Height::fixed(6.0),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

fn offset(leave: f64) -> OpParams {
    let mut p = params(Kind::Offset);
    let OpParams::RotaryOffset { stock_to_leave, top_z, bottom_z, stepdown, stepover, .. } = &mut p else { unreachable!("Rotary Offset") };
    (*stock_to_leave, *top_z, *bottom_z, *stepdown, *stepover) = (leave, Height::fixed(16.0), Height::fixed(2.0), 1.0, 2.0);
    p
}

/// A Contour of the 10 mm box at the origin, Z 0 to 5, through the bar.
fn contour(compensation: Compensation) -> OpParams {
    OpParams::Contour {
        floor_stock: 0.0,
        tilt: None,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(30.0),
        retract_z: Height::fixed(28.0),
        top_z: Height::fixed(5.0),
        bottom_z: Height::fixed(0.0),
        stepdown: 2.5,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        side: Side::Auto,
        lead: Lead::Perpendicular { length: 6.0 },
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: camcraft_app::machining3d::Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: Links { approach: Approach { compensation, ..Approach::DEFAULT }, ..Links::PLANAR },
        chain_overrides: Vec::new(),
        finish: None,
        finish_feed: None,
        picks: Default::default(),
    }
}

fn flow() -> OpParams {
    let mut p = params(Kind::Flow);
    let OpParams::RotaryFlow { stepdown, .. } = &mut p else { unreachable!("Rotary Flow") };
    *stepdown = Some(1.0);
    p
}

/// The bar in its blank, the tools, ROUGH (`tool`, not generated) and OP.
fn document(tool: Tool, src: SrcRef, rough: OpParams) -> World {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, AddTool::new(&world, "BN-0600", ball()).expect("ball"));
    let rough_tool = if tool == ball() { "BN-0600" } else { "MILL" };
    if rough_tool == "MILL" {
        h.execute(&world, AddTool::new(&world, "MILL", tool).expect("rough tool"));
    }
    let loc = Location { pos: Point3::new(2.0, 0.0, 0.0), rot: quat_from_axis_angle(1, std::f64::consts::FRAC_PI_2) };
    h.execute(&world, SetStock::new(&world, StockShape::Cylinder { diameter: 18.0, height: 14.0 }, loc).expect("stock"));
    h.execute(&world, ImportModel::from_mesh("bar", Mesh::from_facets(laid_at(72))));
    h.execute(&world, ImportModel::from_mesh("box", cube(Point3::ZERO, Point3::new(10.0, 10.0, 5.0))));
    h.execute(&world, CreateOperation::new(&world, "ROUGH", rough_tool, src, rough).expect("rough"));
    h.execute(&world, CreateOperation::new(&world, "OP", "BN-0600", band_picks(&world), flow()).expect("flow"));
    world
}

fn generate(world: &World, name: &str) {
    History::default().execute(world, GenerateOperation::new(world, name).expect("generate"));
    assert_eq!(status(world, name), OpStatus::Ok, "{name} generates fresh");
}

fn both(tool: Tool, src: SrcRef, rough: OpParams) -> World {
    let world = document(tool, src, rough);
    generate(&world, "ROUGH");
    generate(&world, "OP");
    world
}

fn face_ahead(tool: Tool) -> World {
    both(tool, SrcRef::Stock, face(false))
}

fn status(world: &World, name: &str) -> OpStatus {
    operation::status_of(world, &model::find_by_name(world, name).expect("op"))
}

fn cache(world: &World, name: &str) -> Toolpath {
    model::find_by_name(world, name).and_then(|e| model::toolpath_of(world, &e)).expect("cached")
}

fn skipped(world: &World) -> usize {
    let count = |n: &String| n.split(" skipped ").nth(1)?.split(' ').next()?.parse::<usize>().ok();
    cache(world, "OP").path.notes.iter().filter_map(count).sum()
}

/// OP alone: ROUGH never generated.
fn alone() -> World {
    let world = document(end_mill(10.0), SrcRef::Stock, face(false));
    generate(&world, "OP");
    world
}

/// OP, generated again, is the program it is with nothing read ahead.
fn is_alone(tag: &str, world: &World) {
    generate(world, "OP");
    let (a, b) = (cache(world, "OP").path, cache(&alone(), "OP").path);
    assert_eq!(a.moves, b.moves, "{tag}");
    assert_eq!(a.notes, b.notes, "{tag}");
}

fn reads(tag: &str, world: &World) {
    let alone = skipped(&alone());
    assert!(skipped(world) > alone + 20, "{tag}: {} skipped, {alone} alone", skipped(world));
}

#[test]
fn a_real_rotary_offset_ahead_is_read_and_no_stock_it_left_is_skipped() {
    let alone = alone();
    let blocking = |w: &World| cache(w, "OP").warnings.iter().filter(|x| x.blocks_post()).count();
    for leave in [0.5, 0.0] {
        let world = both(ball(), SrcRef::Entity("bar".into()), offset(leave));
        reads(&format!("leave {leave}"), &world);
        assert!(blocking(&world) <= blocking(&alone), "leave {leave}: {:?}", cache(&world, "OP").warnings);
        let missed = stock::missed(&cache(&world, "ROUGH").path.moves, &cache(&world, "OP").path.moves, &cache(&alone, "OP").path.moves, &ball());
        assert_eq!(missed, 0, "leave {leave}: points of stock the stepdown cuts alone and now leaves");
    }
}

#[test]
fn a_contour_compensated_in_the_control_is_not_read() {
    let world = both(end_mill(6.0), SrcRef::Entity("box".into()), contour(Compensation::Computer));
    assert!(cache(&world, "ROUGH").path.comps.is_empty());
    // A groove: it lowers cells, though no whole move of a level is air.
    let notes = cache(&world, "OP").path.notes;
    assert!(notes.iter().any(|n| n.contains("skips the air that 1 earlier operation(s)")), "in computer: {notes:?}");
    let world = both(end_mill(6.0), SrcRef::Entity("box".into()), contour(Compensation::Control));
    assert!(!cache(&world, "ROUGH").path.comps.is_empty(), "the control moves the wall");
    is_alone("in control", &world);
}

#[test]
fn an_indexable_end_mill_is_not_read() {
    let facts = camcraft_tools::milling_cutter::IndexableFacts {
        nominal_diameter: 10.0,
        max_diameter: 10.0,
        diameter_basis: camcraft_tools::milling_cutter::DiameterBasis::Nominal,
        lead_angle_deg: Some(90.0),
        apmx: 10.0,
        max_ramp_angle_deg: None,
        insert_grade: None,
        body_material: None,
        occupied_seats: 2,
        engaged_edges_per_insert: 1,
    };
    let world = face_ahead(Tool { indexable: Some(facts), ..end_mill(10.0) });
    is_alone("indexable", &world);
}

#[test]
fn an_end_mill_corner_edited_to_the_same_path_makes_the_stepdown_stale() {
    let world = face_ahead(end_mill(10.0));
    let sig = cache(&world, "ROUGH").path_sig();
    let reshape = ReshapeTool::new(&world, "MILL", Tool { corner_r: 1.0, ..end_mill(10.0) }, None).expect("reshape");
    History::default().execute(&world, reshape);
    generate(&world, "ROUGH");
    assert_eq!(cache(&world, "ROUGH").path_sig(), sig, "the Face cuts the same path");
    assert_eq!(status(&world, "OP"), OpStatus::Stale, "the corner it is read with is not");
}

#[test]
fn another_pose_on_the_same_tips_makes_the_stepdown_stale() {
    let world = both(end_mill(10.0), SrcRef::Stock, face(true));
    let e = model::find_by_name(&world, "ROUGH").expect("ROUGH");
    let was = cache(&world, "ROUGH");
    let mut path = was.path.clone();
    for m in path.moves.iter_mut().filter(|m| m.axis.is_some()) {
        m.axis = Some([0.6, 0.0, 0.8]);
    }
    let turned = Toolpath::new(path, was.warnings.clone());
    assert_eq!(turned.path_sig(), was.path_sig(), "the tips are the same");
    e.entity_view(&world).set(turned);
    assert_eq!(status(&world, "ROUGH"), OpStatus::Ok);
    assert_eq!(status(&world, "OP"), OpStatus::Stale, "the poses are not");
    // The same tips and axes, another stated C angle.
    let with_c = |c: f64| {
        let mut path = was.path.clone();
        path.moves.iter_mut().for_each(|m| m.rotary = Some(c));
        e.entity_view(&world).set(Toolpath::new(path, was.warnings.clone()));
    };
    with_c(0.0);
    generate(&world, "OP");
    with_c(10.0);
    assert_eq!(status(&world, "OP"), OpStatus::Stale, "the C angle is not the same");
}

#[path = "rotary_flow_prior_reads/posted.rs"]
mod posted;
#[path = "rotary_flow_prior_reads/at_post.rs"]
mod at_post;

/// The independent check: points of the blank, judged by the real tool
/// along the real moves (no margin, no cells).
mod stock {
    use super::{Move, MoveKind, Point3, Tool, ToolKind};

    fn sub(a: Point3, b: Point3) -> Point3 {
        Point3::new(a.x - b.x, a.y - b.y, a.z - b.z)
    }

    /// Signed distance of `p` from the cutting part of `t` at `tip`, pose `n`.
    fn sd(t: &Tool, p: Point3, tip: Point3, n: Point3) -> f64 {
        let (r, c) = (0.5 * t.diameter, if t.kind == ToolKind::BallNose { 0.5 * t.diameter } else { t.corner_r });
        let w = sub(p, tip);
        let h = w.dot(n);
        let q = Point3::new(w.x - n.x * h, w.y - n.y * h, w.z - n.z * h);
        let (a, b) = (q.dot(q).sqrt() - (r - c), c - h);
        ((a.max(0.0).powi(2) + b.max(0.0).powi(2)).sqrt() + a.max(b).min(0.0) - c).max(h - t.flute_len)
    }

    /// Whether a feed of `moves` passes the tool within `grow` of `p`.
    fn cut(moves: &[Move], t: &Tool, p: Point3, grow: f64) -> bool {
        // A path that states a pose: nothing counts before the first one.
        let mut held = (!moves.iter().any(|m| m.axis.is_some())).then_some([0.0, 0.0, 1.0]);
        moves.iter().any(|m| {
            let (n0, n1) = (held, m.axis.or(held));
            held = n1;
            let (Some(n0), Some(n1)) = (n0.or(n1), n1) else { return false };
            if m.kind == MoveKind::Rapid {
                return false;
            }
            let v = |n: [f64; 3]| Point3::new(n[0], n[1], n[2]);
            if (0..3).any(|i| (n0[i] - n1[i]).abs() > 1e-9) {
                return sd(t, p, m.from, v(n0)) <= grow || sd(t, p, m.to, v(n1)) <= grow;
            }
            m.segments3(1e-3).into_iter().any(|(a, b)| {
                let at = |s: f64| Point3::new(a.x + (b.x - a.x) * s, a.y + (b.y - a.y) * s, a.z + (b.z - a.z) * s);
                let (mut lo, mut hi) = (0.0, 1.0);
                for _ in 0..35 {
                    let (x, y) = (lo + (hi - lo) / 3.0, hi - (hi - lo) / 3.0);
                    if sd(t, p, at(x), v(n1)) < sd(t, p, at(y), v(n1)) { hi = y } else { lo = x }
                }
                sd(t, p, at(lo), v(n1)) <= grow
            })
        })
    }

    /// The points of the blank that `rough` (by its real tool `t`) left,
    /// that `alone` cuts and `after` does not come near.
    pub fn missed(rough: &[Move], after: &[Move], alone: &[Move], t: &Tool) -> usize {
        let s = 0.83;
        let mut missed = 0;
        for i in 0..17 {
            for j in -11..=11 {
                for k in -11..=11 {
                    let p = Point3::new(2.05 + f64::from(i) * s, f64::from(j) * s + 0.011, f64::from(k) * s + 0.017);
                    let inside = p.x < 15.98 && p.y.hypot(p.z) < 8.98;
                    if inside && !cut(rough, t, p, 0.0) && cut(alone, t, p, -0.03) && !cut(after, t, p, 0.02) {
                        missed += 1;
                    }
                }
            }
        }
        missed
    }
}
