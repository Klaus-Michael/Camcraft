//! The wall-side arc entry and the level-to-level transition of an
//! outside contour (M11.1 follow-up to a hand-test report): the user's
//! own part (`testdata/models/Milling-test.step`, a D-shaped plate with
//! a blind bore) contoured by its whole section with a tangential lead
//! and Entry = Arc, regenerated through the commands, linked level to
//! level as the user picks (`links::Links`). The single-ring wall that
//! pins the level-to-level link is in `wall_arc_ring.rs`; the shared
//! path readers are `wall_arc_support`.
//! Every path must verify silent - against the part SOLID, which is how
//! the blind bore's ring below its floor stopped passing (the depth law).
//!
//! Gate map (M11.1): covers app::commands, motion::machining2d (contour
//! wall arc, seam leads, level link, depth ladder), app::operation,
//! sim::verify, cl::cl.

mod wall_arc_support;

use camcraft_app::cl::{Move, MoveKind, Toolpath};
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::Point3;
use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::machining3d::Entry3D;
use camcraft_app::model;
use camcraft_app::operation::{Height, HeightReference, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::verify::Warning;
use camcraft_app::world::new_world;

use wall_arc_support::{approach, dir_at, dot, fans, transitions};

/// The reported op: Contour, EM-1000-4FL, clearance stock top +20.5,
/// retract stock top +13.5, top = model top, bottom = Z -7 (the report's
/// work offset; here the stock bottom, which resolves to the same Z),
/// stepdown 5, leave 0, blends on, tangential lead r5, Entry = Arc,
/// no tabs, feed 1200 / plunge 300, climb.
fn user_op() -> OpParams {
    OpParams::Contour {
        floor_stock: 0.0,
        stock_to_leave: 0.0,
        clearance_z: Height::of(HeightReference::TopOfStock, 20.5),
        retract_z: Height::of(HeightReference::TopOfStock, 13.5),
        top_z: Height::of(HeightReference::TopOfModel, 0.0),
        bottom_z: Height::of(HeightReference::BottomOfStock, 0.0),
        stepdown: 5.0,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        side: Side::Auto,
        lead: Lead::Tangential { radius: 5.0 },
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 5.0,
        tab_height: 1.0,
        entry: Entry3D::Arc,
        helix_radius: 1.0,
        blend_turns: true, blend_radius: None,
        tilt: None,
        links: camcraft_app::links::Links::PLANAR,
        chain_overrides: Vec::new(),
        finish: None,
        finish_feed: None,
        picks: Default::default(),
    }
}

/// Import the part, a 70 x 70 block from Z -7 to the part's top (Z 20),
/// the tool, the op - and generate it, all through commands.
fn user_job() -> (Toolpath, Vec<Warning>) {
    user_job_with(user_op())
}

fn user_job_with(params: OpParams) -> (Toolpath, Vec<Warning>) {
    let world = new_world();
    let mut h = History::default();
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/Milling-test.step");
    let imp = ImportModel::new(&path).expect("the user's STEP imports");
    let name = imp.name().to_string();
    h.execute(&world, imp);
    let loc = Location { pos: Point3::new(0.0, 0.0, -7.0), ..Default::default() };
    let stock = SetStock::new(&world, StockShape::Box { dx: 70.0, dy: 70.0, dz: 27.0 }, loc);
    h.execute(&world, stock.expect("block stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, "EM-1000-4FL", tool).expect("tool"));
    let op = CreateOperation::new(&world, "C1", "EM-1000-4FL", SrcRef::Entity(name), params);
    h.execute(&world, op.expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "C1").expect("generate"));
    let e = model::find_by_name(&world, "C1").expect("op");
    let tp = model::toolpath_of(&world, &e).expect("cached path");
    (tp.path.clone(), tp.warnings.clone())
}

/// #6262: the one warning a silent path may carry is the stand-in dive
/// advice (#5730) for a named axial drop into uncut stock at a wall arc's
/// start. Every other warning (a gouge, a crossing, any hazard) still
/// fails. Returns the warnings that are not that advice, after checking
/// that the advice, when present, is one warning whose dive count matches
/// the named dives in the notes.
fn hazards(t: &Toolpath, w: &[Warning]) -> Vec<Warning> {
    let named = t.notes.iter().filter(|n| n.contains("axial dive into uncut stock instead")).count();
    let advice: Vec<_> = w.iter().filter(|w| matches!(w, Warning::StandInDive { .. })).collect();
    match advice.as_slice() {
        [] => assert_eq!(named, 0, "a named dive with no StandInDive warning: {:?}", t.notes),
        [Warning::StandInDive { dives, .. }] => assert_eq!(*dives, named, "{:?}", t.notes),
        _ => panic!("more than one StandInDive warning: {advice:?}"),
    }
    w.iter().filter(|w| !matches!(w, Warning::StandInDive { .. })).cloned().collect()
}

#[test]
fn the_reported_outside_contour_enters_every_level_on_one_arc() {
    let (t, w) = user_job();
    assert!(t.is_chained() && t.all_finite());
    // The verifier speaks silent: no gouge, no crossing - the 35 the
    // report carried were 14 lead gouges in the bore ring and 21
    // lead-in/lead-out crossings at the two seams. #6262: the deeper
    // levels' wall-arc drops into uncut stock are named stand-in dives,
    // the one advice allowed here.
    assert_eq!(hazards(&t, &w), Vec::new(), "{:?}", t.notes);
    assert!(w.iter().any(|w| matches!(w, Warning::StandInDive { .. })), "the arc drops are named: {:?}", t.notes);
    let summary = t.status_summary("C1", w.len(), Default::default());
    // #2004: the stock top is Top Z 20, so the air level at Z 20 is gone.
    assert!(summary.contains("6 level(s)"), "{summary}");
    let notes = t.notes.join(" | ");
    assert!(!notes.contains("needs bounded air"), "the arc is no longer refused on the wall: {notes}");
    // The seams: no lead-in and lead-out left crossing - the seam law
    // writes "kept as planned" only when it could not part a crossing
    // pair, so its absence is the no-crossing-left check. Before #689 the
    // rings' fitted walks ended on a chord whose tangent kinked at the
    // seam, and the lead-out was re-solved to close on the lead-in's
    // start; a closed ring now fits whole, so the tangents agree and the
    // leads part without the re-solve - either way none is kept crossed.
    assert!(!notes.contains("kept as planned"), "{notes}");
    // The bore ring of the section takes no arc beside its wall: held
    // below (`bore` is empty). On the coarse mesh before #689 it was
    // refused by name ("no arc fits beside the wall"); on the capped
    // mesh that refusal no longer arises, and the note was never the law.
    // M11.2 B: the outer ring's lead-in starts about 4.4 deg off the X
    // axis - an oblique vertical plane, which no G17/G18/G19 names - so
    // its entries stay certified chord fans, and the path says so once.
    let oblique = "entry: oblique vertical arc posted as chords - no standard plane";
    assert_eq!(t.notes.iter().filter(|n| *n == oblique).count(), 1, "{notes}");
    assert!(!t.moves.iter().any(|m| m.arc.is_some_and(|a| !a.plane.is_xy())), "no axis-plane entry here");

    let levels = [15.0, 10.0, 5.0, 0.0, -5.0, -7.0];
    // The outer ring's entries stand beyond the part's R30 arc; the bore
    // ring's (inside R12.5) are counted apart.
    let outer = |m: &Move| m.to.x.hypot(m.to.y) > 30.0;
    let all = fans(&t);
    let f: Vec<_> = all.iter().copied().filter(|&(s, _)| outer(&t.moves[s])).collect();
    assert_eq!(f.len(), levels.len(), "one arc entry per level on the outer ring");
    // The bore ring is BLIND (floor Z 0): it is walked at 15..0 and
    // never below - the old ladder walked it at -5 and -7 too, an
    // annulus cut into the solid under the floor that the flat-region
    // verifier could not see. On the coarse mesh its five 5 mm drops
    // found no arc room in the bore's air and grazed by name; on the
    // capped mesh (#689), with the ring fitted whole, a proved arc fits
    // beside the bore wall. Either way an entry there lands on one of the
    // bore's own levels, never below its floor, and the verifier above
    // holds every one of them silent.
    let bore: Vec<_> = all.iter().filter(|&&(s, _)| !outer(&t.moves[s])).collect();
    // Four: one proved arc entry per bore level (15, 10, 5, 0), each
    // a chord fan of an arc entry - no graze, no warning (the verifier
    // silence above covers them: none is a gouge or a crossing).
    assert_eq!(bore.len(), 4, "one arc entry per bore level: {bore:?}");
    for &&(_, e) in &bore {
        let z = t.moves[e - 1].to.z;
        assert!([15.0, 10.0, 5.0, 0.0].contains(&z), "a bore entry lands on a bore level, got {z}");
    }
    let ring_levels = |keep: &dyn Fn(f64) -> bool| -> Vec<f64> {
        let mut v: Vec<f64> = t
            .moves
            .iter()
            .filter(|m| m.kind == MoveKind::Feed && m.from.z == m.to.z && keep(m.to.x.hypot(m.to.y)))
            .map(|m| m.to.z)
            .collect();
        v.dedup();
        v
    };
    assert_eq!(ring_levels(&|d| d < 13.0), [15.0, 10.0, 5.0, 0.0], "the bore ring ends at its floor");
    assert_eq!(ring_levels(&|d| d > 30.0), levels, "the outer wall goes to the bottom");
    assert!(
        notes.contains("ends at its floor Z 0.000") && notes.contains("levels below skipped (-5.000, -7.000)"),
        "{notes}"
    );
    for (k, &(s, e)) in f.iter().enumerate() {
        let last = &t.moves[e - 1];
        assert_eq!(last.to.z, levels[k], "entry {k} lands on its level");
        assert!(e - s >= 4, "entry {k} is a chord fan, not one diagonal: {} chords", e - s);
        // The fan is tangent to the lead-in at the bottom: its last
        // chord heads the way the lead-in arc starts, and nearly level.
        let lead_in = &t.moves[e];
        assert!(lead_in.arc.is_some() && lead_in.to.z == levels[k], "the lead-in follows the arc");
        assert!(dot(dir_at(last, false), dir_at(lead_in, true)) > 0.999, "entry {k} meets the lead-in tangent");
        let drop = last.from.z - last.to.z;
        assert!(drop < 0.1, "entry {k}'s last chord is near level: {drop}");
        // The tangential lead lands on the wall tangent to the walk.
        let walk = &t.moves[e + 1];
        assert!(dot(dir_at(lead_in, false), dir_at(walk, true)) > 0.999, "lead-in {k} joins the wall tangent");
        // The transition reads as the standard sequence: first entry
        // from clearance; each deeper level feeds the rest at plunge
        // feed onto the level above. #2004: before, the second level
        // rapided onto the air level at the stock top Z 20 with no
        // plunge; now the level above it is a cut level under the
        // stock top, so it takes the plunge as the deeper levels do.
        // #8279: the first level takes one too, from the plunge height
        // over the stock top down to it.
        let seq = approach(&t, s);
        let want: &[&str] = match k {
            0 => &["rapid-across", "rapid-down", "plunge"],
            _ => &["rapid-up", "rapid-across", "rapid-down", "plunge"],
        };
        assert_eq!(seq, want, "entry {k}'s approach");
        // No rapid ends inside the stock: each rapid-down of an entry
        // stops at the plunge height (2 mm) over the stock top Z 20.
        let down = t.moves[..s].iter().rev().find(|m| m.kind == MoveKind::Rapid).expect("a rapid before the entry");
        assert!((down.to.z - 22.0).abs() <= 1e-9, "entry {k}'s rapid ends at Z {}, not 2 mm over the stock", down.to.z);
    }
    // Plunges left: the outer ring's deeper approaches to the arc top
    // (6, one on each level), the bore ring's the same way for its arc
    // entries, and one graze per bore level that took no arc (all five
    // grazed on the coarse mesh before #689).
    let plunges = t.moves.iter().filter(|m| m.kind == MoveKind::Plunge).count();
    // 6 outer + 4 bore + 0 grazes. #8279: the first level of each ring
    // plunges too, from the plunge height over the stock top.
    assert_eq!(plunges, 10);
}

#[test]
fn the_users_part_links_levels_as_the_user_picks() {
    use camcraft_app::links::{Link, Links};
    let outer = |m: &Move| m.to.x.hypot(m.to.y) > 30.0;
    // Default: every level change of either ring lifts to the retract
    // plane (stock top + 13.5 = Z 33.5) before the next entry.
    let (t, w) = user_job();
    assert_eq!(hazards(&t, &w), Vec::new(), "{:?}", t.notes);
    for (above, below, between) in transitions(&t) {
        let top = between.iter().map(|m| m.to.z).fold(f64::NEG_INFINITY, f64::max);
        assert!(top >= 33.5, "{above} -> {below}: retracts, got {top}");
    }
    // Stay down and ramp: each ring all the way down, ramping along
    // itself at <= 3 deg; only the ring-to-ring move retracts.
    let mut op = user_op();
    if let OpParams::Contour { links, .. } = &mut op {
        *links = Links { level: Link::KeepDown, transition: Some(Entry3D::Ramp), ramp_angle: 3.0, ..Links::PLANAR };
    }
    let (t, w) = user_job_with(op);
    assert_eq!(hazards(&t, &w), Vec::new(), "{:?}", t.notes);
    let tr = transitions(&t);
    let levels: Vec<f64> = std::iter::once(tr[0].0).chain(tr.iter().map(|x| x.1)).collect();
    assert_eq!(
        levels,
        // #2004: each ring starts one stepdown under the stock top Z 20.
        [15.0, 10.0, 5.0, 0.0, -5.0, -7.0, 15.0, 10.0, 5.0, 0.0],
        "ring by ring: the outer wall to the bottom, then the bore to its floor"
    );
    let tan = 3.0_f64.to_radians().tan();
    for (k, (above, below, between)) in tr.iter().enumerate() {
        if k == 5 {
            // Outer ring's bottom -> the bore ring's top: a new ring.
            let top = between.iter().map(|m| m.to.z).fold(f64::NEG_INFINITY, f64::max);
            assert!(top >= 33.5, "ring to ring retracts, got {top}");
            continue;
        }
        for m in between {
            assert_eq!(m.kind, MoveKind::Feed, "{above} -> {below}: {m:?}");
            assert!(m.to.z <= *above + 1e-9 && m.to.z >= *below - 1e-9, "{above} -> {below}: {m:?}");
            let run = (m.to.x - m.from.x).hypot(m.to.y - m.from.y);
            assert!(m.from.z - m.to.z <= run * tan + 1e-9, "{above} -> {below}: steeper than 3 deg: {m:?}");
            assert_eq!(outer(m), k < 6, "the ramp rides its own ring: {m:?}");
        }
    }
}
