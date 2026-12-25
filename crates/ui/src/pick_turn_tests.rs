//! #6290 pins: the pick lines (violet) ride the playhead's work turn
//! with the steel they lie on - a pick on a turning part draws the
//! turned edge, a pick on a fixture declared fixed stays put - and the
//! memo never serves an unturned set to a turned frame. Positions only.
//! Provenance: our own tests over our own display transform (#4266);
//! no vendor material consulted.

use std::sync::Arc;

use camcraft_app::commands::{ImportModel, SetFixtureFixed, TagFixture};
use camcraft_app::geometry::{Mesh, Point3, cube, feature};
use camcraft_app::model;
use camcraft_app::operation::{FeatureSel, GeoSel};
use camcraft_app::sim::{Script, Seg, WorkTurn};

use crate::interact::{selection_feature_lines, selection_feature_lines_fresh};
use crate::points_pick::PointsPick;
use crate::state::{Sim, State};

fn place(state: &mut State, name: &str, lo: [f64; 3], hi: [f64; 3]) {
    let (lo, hi) = (Point3::new(lo[0], lo[1], lo[2]), Point3::new(hi[0], hi[1], hi[2]));
    state.history.execute(&state.world, ImportModel::from_mesh(name, Mesh::from_facets(cube(lo, hi).facets.to_vec())));
    state.doc_version += 1;
}

/// One single-edge chain of `name` off the A line (every point at
/// z = `z`), so the turn visibly carries it.
fn edge(state: &State, name: &str, z: f64) -> GeoSel {
    let e = model::find_by_name(&state.world, name).expect("entity");
    let f = model::features_of(&state.world, &e).expect("features");
    let chain = feature::chains(&f)
        .into_iter()
        .find(|c| c.edges.len() == 1 && feature::chain_points(&f, c).iter().all(|p| (p[2] - z).abs() < 1e-9))
        .expect("a top edge")
        .id;
    GeoSel { entity: name.into(), feature: FeatureSel::Chain(chain) }
}

/// A paused playhead whose frame carries an A turn about +X through
/// the origin (the #4266 reviewed pose: the turn is -90 degrees).
fn play(state: &mut State) {
    let mut sc = Script { ops: vec!["Op1".to_owned()], ..Default::default() };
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
        work: Some(WorkTurn { origin: [0.0; 3], dir: [1.0, 0.0, 0.0] }),
    });
    sc.cum.push(1.0);
    sc.total = 1.0;
    state.sim_script_cache = Some((state.doc_version, Arc::new(sc)));
    state.sim = Some(Sim { t: 0.5, playing: false, speed: 1.0 });
}

fn show(state: &mut State, picks: Vec<GeoSel>) {
    state.points_pick = Some(PointsPick { setup: "Setup1".into(), picks });
}

/// The lines as a sorted multiset of bit patterns (order-free compare).
fn bag(lines: &[[f32; 6]]) -> Vec<[u32; 6]> {
    let mut v: Vec<[u32; 6]> = lines.iter().map(|l| l.map(f32::to_bits)).collect();
    v.sort_unstable();
    v
}

/// The issue's pin: at a playhead with a non-zero A turn, a pick on the
/// turning part draws the turned edge; a pick on a fixed fixture is
/// unchanged; both shown together are the two answers, and the memo's
/// answer is a fresh build's in either frame.
#[test]
fn picks_ride_the_work_turn_with_their_steel_and_a_fixed_fixtures_picks_stay() {
    let mut state = State::new();
    place(&mut state, "Part", [40.0, 0.0, 0.0], [50.0, 10.0, 10.0]);
    place(&mut state, "Jaw", [0.0, 40.0, 0.0], [10.0, 50.0, 10.0]);
    state.history.execute(&state.world, TagFixture::new(&state.world, "Jaw", None).expect("tag"));
    state.history.execute(&state.world, SetFixtureFixed::new(&state.world, "Jaw", true).expect("fixed"));
    state.doc_version += 1;
    let (part, jaw) = (edge(&state, "Part", 10.0), edge(&state, "Jaw", 10.0));

    // The unturned answers, transport down.
    show(&mut state, vec![part.clone()]);
    let plain_part = selection_feature_lines(&state).to_vec();
    show(&mut state, vec![jaw.clone()]);
    let plain_jaw = selection_feature_lines(&state).to_vec();
    assert!(!plain_part.is_empty() && !plain_jaw.is_empty(), "both picks draw");

    play(&mut state);
    let view = crate::work_turn::play_view(&state).expect("the playhead carries a turn");
    assert!(view.angle.abs() > 1e-6, "a non-zero A turn: {}", view.angle);

    show(&mut state, vec![part.clone()]);
    let mut expected = plain_part.clone();
    crate::work_turn::turn_lines(&mut expected, Some(&view));
    assert_ne!(expected, plain_part, "the turn moves this edge");
    let drawn = selection_feature_lines(&state).to_vec();
    assert_eq!(drawn, expected, "the part's pick lies on the turned edge, not the unturned pose");
    assert_eq!(drawn, selection_feature_lines_fresh(&state), "the memo serves the turned set");
    // Frame cost: a paused playhead builds and turns nothing again.
    let (builds, turns) = (crate::pick_line_memo::pick_line_builds(), crate::pick_line_memo::pick_line_turns());
    assert_eq!(selection_feature_lines(&state).to_vec(), expected, "a still frame reads the same turned set");
    assert_eq!(crate::pick_line_memo::pick_line_builds(), builds, "a still frame builds no line");
    assert_eq!(crate::pick_line_memo::pick_line_turns(), turns, "a still frame turns nothing again");

    show(&mut state, vec![jaw.clone()]);
    assert_eq!(selection_feature_lines(&state).to_vec(), plain_jaw, "a fixed fixture's pick stays in the machine frame");

    show(&mut state, vec![part, jaw.clone()]);
    let both = selection_feature_lines(&state).to_vec();
    assert_eq!(bag(&both), bag(&[expected, plain_jaw].concat()), "each pick rides its own steel's frame");
    assert_eq!(both, selection_feature_lines_fresh(&state), "the memo serves a fresh build's mixed set");

    // Transport down again: the unturned set comes back (no turned
    // answer served from the memo to an unturned frame, nor back).
    state.sim = None;
    let part = edge(&state, "Part", 10.0);
    show(&mut state, vec![part]);
    assert_eq!(selection_feature_lines(&state).to_vec(), plain_part, "no playhead: the picks draw unturned");
}

/// The resolved outlines a highlight draws, flattened (the points of
/// every polyline, then the picked vertices).
fn outline(state: &State) -> Vec<[f64; 3]> {
    let r = crate::pick_highlight::resolved_selected(state);
    r.polylines.iter().flat_map(|p| p.pts.iter().copied()).chain(r.vertices.iter().copied()).collect()
}

/// The user's hand test (#6290 review): an op selected with its
/// Geometry picks shown also draws them as the screen-space highlight
/// (`pick_highlight::resolved_selected`, painted by
/// `pick_highlight_mesh::paint_selected`). That second copy rides the
/// same turn - no unturned loop floats beside the turned part - and a
/// paused playhead resolves nothing again.
#[test]
fn an_open_ops_geometry_highlight_rides_the_work_turn_too() {
    use camcraft_app::commands::{AddTool, CreateOperation};
    use camcraft_app::operation::{Height, OpParams, SrcRef};

    let mut state = State::new();
    place(&mut state, "Part", [40.0, 0.0, 0.0], [50.0, 10.0, 10.0]);
    let tool = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t);
    state.history.execute(&state.world, AddTool::new(&state.world, "BN-0600", tool.expect("ball")).expect("tool"));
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
    let src = SrcRef::Selection(vec![edge(&state, "Part", 10.0)]);
    let op = CreateOperation::new(&state.world, "OP", "BN-0600", src, params).expect("create");
    state.history.execute(&state.world, op);
    state.doc_version += 1;
    state.op_ui.name = "OP".into();

    let plain = outline(&state);
    assert!(!plain.is_empty(), "the open op's pick is highlighted");
    play(&mut state);
    let view = crate::work_turn::play_view(&state).expect("the playhead carries a turn");
    let expected: Vec<[f64; 3]> = plain
        .iter()
        .map(|&p| camcraft_app::sim_machine_view::turn_point(view.origin, view.dir, p, view.angle))
        .collect();
    let drawn = outline(&state);
    assert_eq!(drawn.len(), expected.len(), "one outline, turned");
    for (d, e) in drawn.iter().zip(&expected) {
        assert!(d.iter().zip(e).all(|(a, b)| (a - b).abs() < 1e-9), "the highlight lies on the turned edge: {d:?} vs {e:?}");
    }
    let builds = crate::pick_highlight::selection_builds(&state);
    let _ = outline(&state);
    assert_eq!(crate::pick_highlight::selection_builds(&state), builds, "a still frame resolves nothing again");
    state.sim = None;
    assert_eq!(outline(&state), plain, "no playhead: the highlight draws unturned");
}
