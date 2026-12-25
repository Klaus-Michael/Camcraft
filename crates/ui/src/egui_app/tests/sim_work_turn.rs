//! #4266 review findings 1-3 as scene tests: the work turn turns only
//! the steel that turns with the work (a fixed fixture stays in the
//! machine frame); one display frame shares the turn between the
//! marker, the cached toolpath lines, the model and the ground shadow;
//! and the turned geometry is cached under its actual inputs - a
//! paused playhead computes nothing again, a scrubbed one rebuilds. A
//! path and its direction arrows (#2261) are one turn entry.
//! No pixels: positions and counters only. Provenance: our own tests
//! over our own display transform; no vendor material consulted.

// #4500: the transport bar states the tilt chain's joint words; the
// module itself carries the details. Declared here, not in `tests.rs`,
// which holds a `source_size` budget at its limit (the review of
// #5250: add no line to a budgeted file at its limit).
mod sim_rotary_words;
mod part_near; // the 400-line law
use part_near::part_near;
// #6865: the indexed (3+2) op's work turn on the real timeline.
mod sim_indexed_turn;

use std::sync::Arc;

use camcraft_app::commands::{ImportModel, SetFixtureFixed, TagFixture};
use camcraft_app::fixture;
use camcraft_app::geometry::{Mesh, Point3, cube};
use camcraft_app::model;
use camcraft_app::schema::Location;
use camcraft_app::sim::{Script, Seg, WorkTurn};

use super::*;
use crate::state::Sim;

/// An A rotary about +X through the origin, the mill-turn line.
fn work() -> WorkTurn {
    WorkTurn { origin: [0.0; 3], dir: [1.0, 0.0, 0.0] }
}

/// A standstill frame at the reviewer's pose: the tool axis stands at
/// -Y (the B turn's angles, held), the tip at `[0, 5, 0]`, the work
/// turn carried about `op`'s name.
fn posed_script(op: &str, work: Option<WorkTurn>) -> Script {
    let mut sc = Script { ops: vec![op.to_owned()], ..Default::default() };
    sc.segs.push(Seg {
        from: Point3::new(0.0, 5.0, 0.0),
        to: Point3::new(0.0, 5.0, 0.0),
        arc: None,
        secs: 1.0,
        dwell: 0.0,
        feed: Some(100.0),
        op: 0,
        abc: ([90.0, 0.0, 0.0], [90.0, 0.0, 0.0]),
        pl: 1.0,
        rl: 0.0,
        rot: None,
        work,
    });
    sc.cum.push(1.0);
    sc.total = 1.0;
    sc
}

/// Play the transport paused on `sc`'s pose.
fn play(state: &mut State, sc: Script) {
    state.sim_script_cache = Some((state.doc_version, Arc::new(sc)));
    state.sim = Some(Sim { t: 0.5, playing: false, speed: 1.0 });
}

fn place(state: &mut State, name: &str, lo: [f64; 3], hi: [f64; 3]) {
    let (lo, hi) = (Point3::new(lo[0], lo[1], lo[2]), Point3::new(hi[0], hi[1], hi[2]));
    state.history.execute(&state.world, ImportModel::from_mesh(name, Mesh::from_facets(cube(lo, hi).facets.to_vec())));
    state.doc_version += 1;
}

fn tag(state: &mut State, name: &str) {
    state.history.execute(&state.world, TagFixture::new(&state.world, name, None).expect("tag"));
    state.doc_version += 1;
}

/// The reviewed pose stands -Y upright with the -90ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â° turn: a point at
/// `[0, 5, 0]` is carried to `[0, 0, -5]` about the A line.
#[test]
fn the_reviewed_pose_carries_the_point_the_reviewer_wrote() {
    let out = camcraft_app::sim_machine_view::posed_tool([0.0, 5.0, 0.0], [0.0, -1.0, 0.0], &work());
    let (p, axis) = out.expect("the pose stands upright");
    assert!(
        p.iter().zip([0.0, 0.0, -5.0]).all(|(a, b)| (a - b).abs() < 1e-9),
        "the marker sits on the carried tip: {p:?}"
    );
    assert_eq!(axis, [0.0, 0.0, 1.0]);
}

/// Review finding 1: a turning fixture rides the turn, a fixture
/// declared fixed does not - the same membership the gate judges with
/// (`fixture::workholding_for`), applied before every scene transform.
#[test]
fn the_scene_turns_the_turning_fixture_and_keeps_the_fixed_one() {
    let mut state = State::new();
    place(&mut state, "TurnJaw", [40.0, 0.0, 0.0], [50.0, 10.0, 10.0]);
    place(&mut state, "FixedJaw", [0.0, 40.0, 0.0], [10.0, 50.0, 10.0]);
    tag(&mut state, "TurnJaw");
    tag(&mut state, "FixedJaw");
    state.history.execute(&state.world, SetFixtureFixed::new(&state.world, "FixedJaw", true).expect("fixed"));
    state.doc_version += 1;
    assert!(
        fixture::def_of(&state.world, &model::find_by_name(&state.world, "FixedJaw").expect("jaw"))
            .is_some_and(|d| d.fixed),
        "the gate keeps the fixed jaw fixed"
    );
    play(&mut state, posed_script("Nothing1", Some(work())));
    let scene = world::collect(&state);
    let steel: Vec<_> = scene.parts.iter().filter(|g| !g.stock && !g.fill).collect();
    assert_eq!(steel.len(), 2, "the two jaws, nothing else");
    // The turning jaw moved: its high corner (50, 10, 10) stands where
    // the turn carries it, (x, y, z) -> (x, z, -y).
    assert!(part_near(&scene.parts, [50.0, 10.0, -10.0], 1e-3), "the turning jaw rides the turn");
    assert!(!part_near(&scene.parts, [50.0, 10.0, 10.0], 1e-3), "no jaw keeps the turning jaw's original corner");
    // The fixed jaw did not move.
    assert!(part_near(&scene.parts, [10.0, 50.0, 10.0], 1e-3), "the fixed jaw stays in the machine frame");
    assert!(!part_near(&scene.parts, [10.0, 10.0, -50.0], 1e-3), "the fixed jaw is never carried");
}

/// Review finding 2: marker, tool body, cached path lines, model and
/// ground shadow share ONE display transform at a nonzero rotary pose.
#[test]
fn one_display_frame_shares_the_turn_between_marker_path_model_and_shadow() {
    let mut state = State::new();
    super::world::seed(&mut state);
    state.ground_shadow = true;
    let sc = posed_script("Contour1", Some(work()));
    // The marker: on the carried tip, never the original point.
    let (p, axis) = crate::egui_app::shell::sim_marker_pose(&sc, 0.5).expect("a pose on the timeline");
    assert!((p[0].abs() + p[1].abs() + (p[2] + 5.0).abs()) < 1e-9, "marker at [0, 0, -5]: {p:?}");
    assert_eq!(axis, [0.0, 0.0, 1.0], "the spindle stands upright");
    play(&mut state, sc);

    // The tool body: drawn whole from the carried tip.
    let scene = world::collect(&state);
    let solids: Vec<_> = scene.parts.iter().filter(|g| !g.stock && !g.fill).collect();
    let tool = solids.last().expect("the posed tool part");
    let zmin = tool.verts.iter().map(|v| f64::from(v[2])).fold(f64::INFINITY, f64::min);
    assert!((zmin + 5.0).abs() < 1e-3, "the tool starts at the carried tip [0, 0, -5]: {zmin}");

    // The model: the block's top-back edge rides the turn.
    assert!(part_near(&scene.parts, [0.0, 30.0, 0.0], 1e-3), "the model is drawn turned");
    assert!(!part_near(&scene.parts, [0.0, 0.0, 30.0], 1e-3), "no scene part keeps the model's original corner");

    // The shadow: built from the TURNED body - the footprint's y span
    // is the turned z span (0..30), not the original 0..60.
    assert!(!scene.shade.shadow.is_empty(), "the turned model casts a shadow");
    let ymax = scene.shade.shadow.iter().map(|v| v[1]).fold(f32::NEG_INFINITY, f32::max);
    // The turned footprint spans y 0..30 (the blur's margin adds a few
    // cells); the unturned block would reach past 60.
    assert!(ymax < 40.0, "the shadow follows the turned body (y max {ymax})");

    // The path: the cached lines read turned, exactly the unturned
    // cache's answer under the SAME turn (one display frame).
    let view = crate::work_turn::play_view(&state).expect("the play view");
    let turned = crate::path_overlay::toolpath_lines(&state);
    assert!(!turned.is_empty(), "the seed's Contour1 draws its path");
    state.sim = None;
    let plain = crate::path_overlay::toolpath_lines(&state);
    assert!(!plain.is_empty(), "the same cache answers the unturned frame too");
    assert_ne!(plain, turned, "the turn moved the path");
    let mut expected = plain;
    crate::work_turn::turn_lines(&mut expected, Some(&view));
    assert_eq!(turned, expected, "one transform, one frame: the path is the model's turn");
}

/// #5221, the reporter's shape: a cylindrical part laid along the
/// rotary's X, a rectangular box stock, the Tormach 4th axis mounted,
/// one Rotary Flow op with its band picked on the laid bar - the real
/// program through the real command machinery, played, scene
/// collected. The plain box stock turns with the work view at a
/// mid-play frame (exactly the machined-mesh and box arms' shared
/// `play_view`), the stock entity passes the membership rule (it is
/// the operation's source material, not fixed steel), and a fixture
/// declared fixed stays in the machine frame while the stock turns.
/// No pixels: vertex places only. Provenance: our own engines and
/// display transform; no vendor material consulted.
#[test]
fn the_rotary_flow_playback_turns_the_box_stock_and_keeps_fixed_steel() {
    use camcraft_app::commands::{
        AddTool, CreateOperation, GenerateOperation, History, ImportModel, LoadMachine, SetStock,
        SetFixtureFixed, TagFixture,
    };
    use camcraft_app::geometry::{feature, Mesh, Point3, Triangle};
    use camcraft_app::operation::{FeatureSel, GeoSel, Height, OpParams, SrcRef};
    use camcraft_app::schema::Location;
    use camcraft_app::stock::StockShape;
    use camcraft_app::tools::catalog;

    // The laid bar: a d12 shank necked to d10, revolved about +Z and
    // relaid along +X (the app rotary fixture's law; 72 facets, the
    // finer revolve the flow kernel's swept-ball guard proves on).
    let meridian: [(f64, f64); 6] =
        [(0.0, -16.0), (6.0, -16.0), (6.0, -2.0), (5.0, 2.0), (5.0, 16.0), (0.0, 16.0)];
    let pt = |rho: f64, z: f64, j: usize| {
        let th = std::f64::consts::TAU * j as f64 / 72.0;
        Point3::new(rho * th.cos(), rho * th.sin(), z)
    };
    let mut revolved = Vec::new();
    for w in meridian.windows(2) {
        let ((ra, za), (rb, zb)) = (w[0], w[1]);
        for j in 0..72 {
            let k = (j + 1) % 72;
            let (a1, a2, b1, b2) = (pt(ra, za, j), pt(ra, za, k), pt(rb, zb, j), pt(rb, zb, k));
            if ra <= 1e-12 {
                revolved.push(Triangle::new(a1, b2, b1));
            } else if rb <= 1e-12 {
                revolved.push(Triangle::new(a1, a2, b2));
            } else {
                revolved.push(Triangle::new(a1, a2, b2));
                revolved.push(Triangle::new(a1, b2, b1));
            }
        }
    }
    let laid: Vec<Triangle> = revolved
        .iter()
        .map(|t| {
            Triangle::new(
                Point3::new(t.a.z, t.a.x, t.a.y),
                Point3::new(t.b.z, t.b.x, t.b.y),
                Point3::new(t.c.z, t.c.x, t.c.y),
            )
        })
        .collect();

    let mut state = State::new();
    let mut h = History::default();
    let tool = catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("catalog ball");
    h.execute(&state.world, AddTool::new(&state.world, "BN-0600", tool).expect("tool"));
    // The mounted 4th axis: its A states the work-turning line.
    h.execute(
        &state.world,
        LoadMachine::builtin(&state.world, "Tormach 770MX + microARC 4").expect("machine"),
    );
    // The reporter's rectangular box stock, centred on the part axis.
    h.execute(
        &state.world,
        SetStock::new(
            &state.world,
            StockShape::Box { dx: 40.0, dy: 18.0, dz: 18.0 },
            Location { pos: Point3::new(-20.0, -9.0, -9.0), ..Default::default() },
        )
        .expect("box stock"),
    );
    h.execute(&state.world, ImportModel::from_mesh("bar", Mesh::from_facets(laid)));
    // Fixed steel beside the part: it must not ride the turn.
    h.execute(
        &state.world,
        ImportModel::from_mesh(
            "FixedJaw",
            Mesh::from_facets(camcraft_app::geometry::cube(Point3::new(40.0, 0.0, 0.0), Point3::new(50.0, 10.0, 10.0)).facets.to_vec()),
        ),
    );
    h.execute(&state.world, TagFixture::new(&state.world, "FixedJaw", None).expect("tag"));
    h.execute(&state.world, SetFixtureFixed::new(&state.world, "FixedJaw", true).expect("fixed"));
    state.doc_version += 1;

    // The flow band's picks: the two edge rings of the neck (x 2, x 16).
    let bar = model::find_by_name(&state.world, "bar").expect("bar");
    let f = model::features_of(&state.world, &bar).expect("features");
    let mut items: Vec<([f64; 3], GeoSel)> = feature::chains(&f)
        .into_iter()
        .filter_map(|c| {
            let pts = feature::chain_points(&f, &c);
            let at = |s: f64| pts.iter().all(|p| (p[0] - s).abs() < 1e-4);
            let on_band = at(2.0) || at(16.0);
            let n = pts.len() as f64;
            let key =
                pts.iter().fold([0.0f64; 3], |a, p| [a[0] + p[0] / n, a[1] + p[1] / n, a[2] + p[2] / n]);
            on_band.then(|| (key, GeoSel { entity: "bar".into(), feature: FeatureSel::Chain(c.id) }))
        })
        .collect();
    items.sort_by(|a, b| {
        a.0[0].total_cmp(&b.0[0]).then(a.0[1].total_cmp(&b.0[1])).then(a.0[2].total_cmp(&b.0[2]))
    });
    assert!(items.len() >= 2, "the band's two edge rings must exist, got {}", items.len());
    let params = OpParams::RotaryFlow {
        tolerance: 0.1,
        stepover: Some(2.0),
        clearance_z: Height::fixed(25.0),
        retract_z: None,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        link_style: camcraft_app::multiaxis::RotaryLinkStyle::Lift,
        lateral_shift: 0.0,
        lead_deg: 0.0,
        lag_deg: 0.0,
        max_tilt_deg: 60.0,
        pass_lead: camcraft_app::multiaxis::RotaryLead::None,
        stated_axis: None,
        stock_to_leave: 0.0,
        stepdown: None,
        max_passes: None,
    };
    h.execute(
        &state.world,
        CreateOperation::new(
            &state.world,
            "OP",
            "BN-0600",
            SrcRef::Selection(items.into_iter().map(|(_, g)| g).collect()),
            params,
        )
        .expect("create"),
    );
    h.execute(&state.world, GenerateOperation::new(&state.world, "OP").expect("generate"));
    state.doc_version += 1;

    // The playback script: every segment carries the work-turn line,
    // and the stock entity passes the membership rule.
    let sc = crate::egui_app::shell::sim_script(&state);
    assert!(sc.total > 0.0, "the Rotary Flow program scripted");
    assert!(
        !sc.segs.is_empty() && sc.segs.iter().all(|s| s.work.is_some()),
        "every segment of the rotary op carries the work turn"
    );
    let stock_name =
        camcraft_app::setup::stock_entity_name(&state.world, camcraft_app::setup::active(&state.world).as_deref());
    let stock_entity = model::find_by_name(&state.world, &stock_name).expect("stock entity");
    assert!(model::is_stock(&state.world, &stock_entity), "the box stock resolves");
    assert!(
        !camcraft_app::fixture::def_of(&state.world, &stock_entity).is_some_and(|d| d.fixed),
        "the stock is not fixed steel"
    );
    assert!(
        crate::work_turn::turns_with_work(&state, &stock_entity),
        "the stock entity turns with the work"
    );

    // Play at a mid-cut frame and collect: the stock box stands where
    // the turn carries it, the fixed jaw keeps its place.
    state.sim_script_cache = Some((state.doc_version, Arc::new(sc)));
    let mid = state.sim_script_cache.as_ref().and_then(|(_, sc)| {
        let t = sc.total * 0.5;
        Some(t).filter(|t| t.is_finite())
    });
    // The unturned box first (transport down), then the played frame:
    // the drawn box is the unturned verts under the SAME turn - one
    // display frame, the box arm's own `turned_cached` answer.
    state.sim = None;
    let plain = world::collect(&state);
    let plain_stocks: Vec<_> = plain.parts.iter().filter(|g| g.stock && !g.fill).collect();
    assert_eq!(plain_stocks.len(), 1, "the box stock holds the slot");
    let mut expected = plain_stocks[0].verts.clone();
    state.sim = Some(Sim { t: mid.unwrap_or(0.0), playing: false, speed: 1.0 });
    let view = crate::work_turn::play_view(&state).expect("the playhead carries a turn");
    assert!(view.angle.abs() > 1e-6, "the mid-cut pose stands a nonzero turn: {}", view.angle);
    crate::work_turn::turn_verts(&mut expected, Some(&view));
    let scene = world::collect(&state);
    let stocks: Vec<_> = scene.parts.iter().filter(|g| g.stock && !g.fill).collect();
    assert_eq!(stocks.len(), 1, "the box stock holds the slot");
    assert_eq!(stocks[0].verts, expected, "the stock box rides the work turn");
    // The fixed jaw never moves.
    assert!(part_near(&scene.parts, [50.0, 10.0, 10.0], 1e-3), "fixed steel stays in the machine frame");
    assert!(!part_near(&scene.parts, [50.0, 10.0, -10.0], 1e-3), "fixed steel is never carried");
}

/// Review finding 3 at scene level: a paused playhead computes no
/// turned geometry again; a scrub to a new turn (or a new source)
/// builds again.
#[test]
fn a_paused_playhead_turns_no_geometry_again_and_a_scrub_does() {
    let mut state = State::new();
    place(&mut state, "Part", [0.0, 0.0, 0.0], [10.0, 10.0, 10.0]);
    let part = model::find_by_name(&state.world, "Part").expect("part");
    play(&mut state, posed_script("Nothing1", Some(work())));
    let _ = world::collect(&state);
    let builds = state.frame_cache.turned_verts.builds();
    assert_eq!(builds, 1, "the first frame turns the model once");
    for _ in 0..8 {
        let _ = world::collect(&state);
    }
    assert_eq!(state.frame_cache.turned_verts.builds(), builds, "a paused playhead reads the turned cache");
    // A scrub to a different turn: a changed input.
    let mut moved = work();
    moved.origin = [0.0, 0.0, 4.0];
    state.sim_script_cache = Some((state.doc_version, Arc::new(posed_script("Nothing1", Some(moved)))));
    let _ = world::collect(&state);
    assert_eq!(state.frame_cache.turned_verts.builds(), builds + 1, "a scrubbed turn builds again");
    // The transport down (the fallback draw): no turn work at all.
    state.sim = None;
    let _ = world::collect(&state);
    assert_eq!(state.frame_cache.turned_verts.builds(), builds + 1, "no turn, no turned cache work");
    // A new source at the same turn: a moved body builds again.
    model::set_transform(
        &state.world,
        &part,
        Location { pos: Point3::new(30.0, 0.0, 0.0), ..Default::default() },
    );
    state.sim = Some(Sim { t: 0.5, playing: false, speed: 1.0 });
    let _ = world::collect(&state);
    assert_eq!(state.frame_cache.turned_verts.builds(), builds + 2, "a moved source builds its turn again");
}

/// #2261 review finding 1: a path's lines, arrows and marks are one
/// work-turn entry, so each visible path takes one slot of the turn cache
/// and a paused playhead turns none of them again. The arrows ride the
/// same turn as their lines.
#[test]
fn a_paused_playhead_turns_a_path_with_its_arrows_once() {
    let mut state = State::new();
    super::world::seed(&mut state);
    play(&mut state, posed_script("Contour1", Some(work())));
    let before = state.frame_cache.turned_lines.builds();
    let scene = world::collect(&state);
    assert!(!scene.arrows.is_empty(), "the seed's Contour1 shows its direction");
    assert_eq!(state.frame_cache.turned_lines.builds(), before + 1, "one turn entry for the lines and the arrows");
    for _ in 0..8 {
        let _ = world::collect(&state);
    }
    assert_eq!(state.frame_cache.turned_lines.builds(), before + 1, "a paused playhead turns no path again");
    let view = crate::work_turn::play_view(&state).expect("the play view");
    let turned = scene.arrows.flat();
    state.sim = None;
    let mut expected = world::collect(&state).arrows.flat();
    assert_ne!(expected, turned, "the turn moved the arrows");
    crate::work_turn::turn_lines(&mut expected, Some(&view));
    assert_eq!(turned, expected, "the arrows wear their path's turn");
}
