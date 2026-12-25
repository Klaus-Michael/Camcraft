//! #2898: a Circular with several radial passes (rings) linked each
//! ring's floor to the next ring's start with one diagonal rapid - up
//! from the floor and inward at once - through the core the next ring
//! has still to cut. The verifier convicted it and held the post. These
//! pin the link between rings: every lateral rapid rides at or above the
//! stock top, the verifier finds nothing, and a spliced diagonal link of
//! the old shape is still convicted.
//!
//! Provenance: our own fixture (the issue's hole-work numbers: R10,
//! Ø6 cutter, 2 mm steps, Z20 to Z0 in a 90 x 90 x 20 block), specced
//! from the Prime Directive and the shop rule "never traverse through
//! uncut stock"; no vendor material.
//!
//! Gate map: covers camcraft_motion::machining2d (circular),
//! camcraft_sim::verify (rapids).

use std::f64::consts::PI;

use camcraft_motion::cl::{Move, MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::links::Links;
use camcraft_motion::machining2d::{CircularParams, PassStart, circular, entry_warnings};
use camcraft_motion::plunge_law::into_solid_at;
use camcraft_motion::verify::{Mode, ToolGeom, VerifyContext, Warning, verify};

const C: Point2 = Point2 { x: 30.0, y: 30.0 };
const TOP: f64 = 20.0;
const CLEAR: f64 = 30.0;
const R_TOOL: f64 = 3.0;

fn params(entry: Entry3D, links: Links, vault: bool) -> CircularParams {
    CircularParams {
        pass_start: Default::default(),
        links,
        center: C,
        radius: 10.0,
        vault,
        bottom_z: 0.0,
        top_z: TOP,
        tool_diameter: 2.0 * R_TOOL,
        stock_to_leave: 0.0,
        stepover: 2.0,
        stepdown: 2.0,
        clearance_z: CLEAR,
        retract_z: None,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        entry,
        helix_radius: 1.0,
    }
}

fn disk(r: f64) -> Region {
    let pts: Vec<Point2> = (0..256)
        .map(|k| {
            let t = 2.0 * PI * f64::from(k) / 256.0;
            Point2::new(C.x + r * t.cos(), C.y + r * t.sin())
        })
        .collect();
    Region::new(vec![Loop::new(pts).unwrap()]).unwrap()
}

/// The 90 x 90 block about the hole.
fn block() -> Region {
    let sq = |x: f64, y: f64| Point2::new(C.x + x, C.y + y);
    Region::new(vec![Loop::new(vec![sq(-45.0, -45.0), sq(45.0, -45.0), sq(45.0, 45.0), sq(-45.0, 45.0)]).unwrap()]).unwrap()
}

fn lateral(m: &Move) -> bool {
    (m.to.x - m.from.x).hypot(m.to.y - m.from.y) > 1e-6
}

/// The rapids that move in XY under the stock top.
fn low_traverses(t: &Toolpath) -> Vec<usize> {
    t.moves
        .iter()
        .enumerate()
        .filter(|(_, m)| m.kind == MoveKind::Rapid && lateral(m) && m.from.z.min(m.to.z) < TOP - 1e-9)
        .map(|(i, _)| i)
        .collect()
}

fn judge(t: &Toolpath) -> Vec<Warning> {
    let region = disk(10.0);
    let stock = block();
    let tool = ToolGeom {
        radius: R_TOOL,
        nose_radius: 0.0,
        flute_len: 25.0,
        shank_radius: R_TOOL,
        shank_len: 40.0,
        holder_radius: 20.0,
        holder_len: 60.0,
    };
    verify(
        t,
        &VerifyContext {
            region: &region,
            stock: Some(&stock),
            model: None,
            tool: &tool,
            cutter: None,
            mode: Mode::Area,
            stock_top_z: TOP,
            clearance_z: CLEAR,
            stock_to_leave: 0.0,
            gouge_tol: 0.01,
            z_tol: 1e-6,
            finish_tol: None,
            fixtures: &[],
            spindle: None,
            ..Default::default()
        },
    )
}

fn rapids_in_stock(w: &[Warning]) -> Vec<usize> {
    w.iter()
        .filter_map(|w| match *w {
            Warning::RapidInStock { at } => Some(at),
            _ => None,
        })
        .collect()
}

/// The issue's case and its neighbours: every entry, the planar and the
/// default links, flat and vault. Each ring after the first is reached
/// over the stock, and the verifier convicts no rapid.
#[test]
fn the_link_between_circular_rings_clears_the_stock() {
    for entry in [Entry3D::Plunge, Entry3D::Helix, Entry3D::Ramp] {
        for (tag, links) in [("planar", Links::PLANAR), ("default", Links::default())] {
            for vault in [false, true] {
                let t = circular(&disk(10.0), &params(entry, links, vault)).expect("a legal hole");
                let low = low_traverses(&t);
                assert!(low.is_empty(), "{entry:?}/{tag}/vault {vault}: rapids under the stock top at {low:?}: {:?}", low.first().map(|&i| &t.moves[i]));
                let convicted = rapids_in_stock(&judge(&t));
                assert!(convicted.is_empty(), "{entry:?}/{tag}/vault {vault}: verify convicts rapids {convicted:?}");
            }
        }
    }
}

/// The vault of the issue's plunge case cuts three rings (R 5, 3, 1; the
/// rim ring has no depth), so it has two links between rings (onto R 3
/// and 1), each a climb to clearance before the traverse - not a single
/// ring that hides the law. #3755: the flat rings link at depth; a vault
/// ring has its own ladder, and its link keeps the #2898 climb.
#[test]
fn the_issue_case_climbs_to_clearance_between_its_rings() {
    let t = circular(&disk(10.0), &params(Entry3D::Plunge, Links::PLANAR, true)).expect("a legal hole");
    let traverses: Vec<&Move> = t.moves.iter().filter(|m| m.kind == MoveKind::Rapid && lateral(m)).collect();
    let radii: Vec<f64> = traverses.iter().map(|m| ((m.to.x - C.x).hypot(m.to.y - C.y) * 1e6).round() / 1e6).collect();
    for rho in [3.0, 1.0] {
        assert!(radii.contains(&rho), "a traverse onto ring {rho}: {radii:?}");
    }
    assert!(traverses.iter().all(|m| m.from.z >= CLEAR - 1e-9 && m.to.z >= CLEAR - 1e-9), "{traverses:?}");
}

/// The verifier still holds a link of the old shape: one diagonal rapid
/// from a ring's floor up to clearance over the next ring's start.
#[test]
fn a_spliced_diagonal_link_between_rings_is_still_convicted() {
    // #3755: the vault keeps the climb between rings (the flat rings link
    // at depth), so the splice is read on the vault.
    let t = circular(&disk(10.0), &params(Entry3D::Plunge, Links::PLANAR, true)).expect("a legal hole");
    // The first climb off a ring's floor with a traverse after it (the
    // first ring to the next): the two become the one diagonal rapid the
    // old code posted.
    let lift = (0..t.moves.len().saturating_sub(1))
        .find(|&i| {
            let (m, n) = (&t.moves[i], &t.moves[i + 1]);
            m.kind == MoveKind::Rapid && !lateral(m) && m.from.z < TOP - 1e-9 && m.to.z >= CLEAR - 1e-9 && n.kind == MoveKind::Rapid && lateral(n)
        })
        .expect("a climb from the first ring's floor to the next ring");
    let (m, n) = (&t.moves[lift], &t.moves[lift + 1]);
    let diag = Move { from: m.from, to: n.to, ..*m };
    let mut bad = t.clone();
    bad.moves.splice(lift..lift + 2, [diag]);
    assert_eq!(rapids_in_stock(&judge(&t)), Vec::<usize>::new(), "the real path is clean");
    let convicted = rapids_in_stock(&judge(&bad));
    assert!(convicted.contains(&lift), "the diagonal link at move {lift} must be convicted: {convicted:?}");
}

/// #2898 + #3109: a flat multi-ring helix has zero warnings (neither
/// `RapidInStock` nor `Crossing`). #3755: a level has one helix, so the
/// wide helix that could not stand apart from the helix of the next ring
/// has no second helix to cross: it generates and verifies clean.
#[test]
fn a_multi_ring_helix_keeps_both_the_clearance_lift_and_descent_tracking() {
    let t = circular(&disk(10.0), &params(Entry3D::Helix, Links::PLANAR, false)).expect("a legal helix hole");
    assert!(low_traverses(&t).is_empty(), "every inter-ring traverse must ride at clearance");
    let warns = judge(&t);
    assert!(warns.is_empty(), "multi-ring helix must verify clean (no RapidInStock or Crossing): {warns:?}");

    let mut tight = params(Entry3D::Helix, Links::PLANAR, false);
    tight.stepover = 3.0;
    tight.helix_radius = 3.0;
    let t = circular(&disk(10.0), &tight).expect("one helix for each level has no orbit to cross");
    assert!(low_traverses(&t).is_empty(), "every traverse must ride at clearance");
    let warns = judge(&t);
    assert!(warns.is_empty(), "the wide helix must verify clean: {warns:?}");
}

#[test]
fn a_forced_vault_helix_stays_inside_its_band_after_lattice_rounding() {
    use camcraft_motion::machining2d::PassStart;

    let mut p = params(Entry3D::Helix, Links::PLANAR, true);
    p.pass_start = PassStart::Inside;
    p.center.x += 0.49e-6;
    p.helix_radius = 0.7;
    let path = circular(&disk(10.0), &p).expect("the tangent helix fits the inner ring");
    let mut unequal = false;
    for m in path.moves.iter().take_while(|m| (m.from.z - m.to.z).abs() > 1e-9 || m.arc.is_none()) {
        let Some(arc) = m.arc else { continue };
        let r = |q: camcraft_motion::geometry::Point3| (q.x - arc.center.x).hypot(q.y - arc.center.y);
        let (a, b) = (r(m.from), r(m.to));
        unequal |= (a - b).abs() > 1e-7;
        let center_offset = (arc.center.x - p.center.x).hypot(arc.center.y - p.center.y);
        // The CL sweep interpolates the radius between the two endpoint
        // radii. The full swept circle stays inside this bound even if the
        // maximum lies between the ends.
        assert!(center_offset + a.max(b) <= 1.0 + 1e-9, "the entire first helix stays in the R1 band: {m:?}");
    }
    assert!(unequal, "the first descent uses a helix with unequal rounded endpoint radii");
}

#[test]
fn a_forced_vault_never_emits_a_sub_resolution_helix_arc() {
    use camcraft_motion::machining2d::PassStart;
    use camcraft_motion::ring_zig::MIN_ARC_CHORD;

    let mut p = params(Entry3D::Helix, Links::PLANAR, true);
    p.pass_start = PassStart::Inside;
    p.radius = 10.0002;
    p.stepover = 1.75;
    p.top_z = 0.001;
    p.stepdown = 0.002;
    p.links.approach.plunge_height = 0.0;
    p.helix_radius = 0.00015;
    match circular(&disk(10.01), &p) {
        Ok(path) => {
            assert!(!path.moves.is_empty(), "the legal ring ladders still cut");
            for m in path.moves.iter().filter(|m| m.arc.is_some()) {
                let chord = (m.to.x - m.from.x).hypot(m.to.y - m.from.y);
                assert!(chord >= MIN_ARC_CHORD, "this arc can round to one posted XY point: {m:?}");
            }
        }
        Err(err) => {
            let text = format!("{err:?}");
            assert!(text.contains("helix") || text.contains("vault ring"), "the refusal names the geometry: {text}");
        }
    }
}

/// The ring arcs (about the hole's axis, in one plane) of each cut
/// level, top down: `(z, [(move index, radius)])`.
fn ring_arcs_by_level(t: &Toolpath) -> Vec<(f64, Vec<(usize, f64)>)> {
    let mut levels: Vec<(f64, Vec<(usize, f64)>)> = Vec::new();
    for (i, m) in t.moves.iter().enumerate() {
        let Some(arc) = m.arc else { continue };
        let on_axis = (arc.center.x - C.x).hypot(arc.center.y - C.y) < 1e-9;
        if m.kind == MoveKind::Rapid || !on_axis || (m.from.z - m.to.z).abs() > 1e-9 {
            continue;
        }
        let rho = ((m.to.x - C.x).hypot(m.to.y - C.y) * 1e6).round() / 1e6;
        match levels.iter_mut().find(|(z, _)| (*z - m.to.z).abs() < 1e-9) {
            Some((_, arcs)) => arcs.push((i, rho)),
            None => levels.push((m.to.z, vec![(i, rho)])),
        }
    }
    levels
}

/// #3755: the four rings of a flat level are one walk at depth. From the
/// first ring arc of a level to its last, the tool makes no rapid and
/// does not leave the plane: one entry and no lift on each level. The
/// Ramp entry's returns between levels cross the rings and lift by the
/// ring law (#7576), each named.
#[test]
fn circular_rings_link_at_depth() {
    for entry in [Entry3D::Plunge, Entry3D::Helix, Entry3D::Ramp] {
        for (tag, links) in [("planar", Links::PLANAR), ("default", Links::default())] {
            let t = circular(&disk(10.0), &params(entry, links, false)).expect("a legal hole");
            let levels = ring_arcs_by_level(&t);
            assert_eq!(levels.len(), 10, "{entry:?}/{tag}: ten 2 mm levels from Z20 to Z0");
            for (z, arcs) in &levels {
                let (first, last) = (arcs[0].0, arcs[arcs.len() - 1].0);
                let walk = &t.moves[first..=last];
                let lifts = walk.iter().filter(|m| m.kind == MoveKind::Rapid || m.from.z.max(m.to.z) > z + 1e-9).count();
                assert_eq!(lifts, 0, "{entry:?}/{tag}: the rings at Z{z} must link at depth: {walk:?}");
                let dives = walk.iter().filter(|m| m.to.z < m.from.z - 1e-9).count();
                assert_eq!(dives, 0, "{entry:?}/{tag}: one entry at Z{z}, before its first ring");
            }
            let warns = judge(&t);
            assert!(warns.is_empty(), "{entry:?}/{tag}: the linked rings verify clean: {warns:?}");
            let others: Vec<&String> = t
                .notes
                .iter()
                .filter(|n| n.contains("lift") && !n.contains("crossed the rings of the hole"))
                .collect();
            assert!(others.is_empty(), "{entry:?}/{tag}: the only lift may be a named ring-law lift: {others:?}");
            if entry == Entry3D::Ramp {
                // #1807 promotes the ramp entry's level link to keep-down;
                // the ring law (#7576) refuses each return from the inner
                // ring's home to the next level's outer ring home - it
                // crosses the rings between - and names the lift. Ten
                // levels give nine returns.
                assert!(
                    t.notes.iter().any(|n| n.contains("crossed the rings of the hole") && n.contains("9 time(s)")),
                    "{entry:?}/{tag}: the nine level returns lift by name: {:?}",
                    t.notes
                );
            } else {
                assert!(!t.notes.iter().any(|n| n.contains("lift")), "{entry:?}/{tag}: no lift is named: {:?}", t.notes);
            }
        }
    }
}

/// #3755: the link law moves no ring. Each level has the rings R 7, 5, 3
/// and 1, each as two half-turn arcs, as before the change.
#[test]
fn circular_rings_unchanged() {
    for entry in [Entry3D::Plunge, Entry3D::Helix, Entry3D::Ramp] {
        let t = circular(&disk(10.0), &params(entry, Links::PLANAR, false)).expect("a legal hole");
        let levels = ring_arcs_by_level(&t);
        assert_eq!(levels.len(), 10, "{entry:?}: ten levels");
        for (z, arcs) in &levels {
            for rho in [7.0, 5.0, 3.0, 1.0] {
                let n = arcs.iter().filter(|(_, r)| *r == rho).count();
                assert_eq!(n, 2, "{entry:?}: ring R{rho} at Z{z} is two half-turn arcs: {arcs:?}");
            }
            assert_eq!(arcs.len(), 8, "{entry:?}: four rings at Z{z}: {arcs:?}");
        }
    }
}

/// #3755: a lift needs a named reason. A step wider than the swath of the
/// ring law (0.9 of the cutter radius) is not proved as an in-plane link:
/// the tool lifts, the path names the reason, and the verifier finds
/// nothing.
#[test]
fn a_circular_ring_link_that_lifts_names_its_reason() {
    let mut p = params(Entry3D::Plunge, Links::PLANAR, false);
    p.stepover = R_TOOL;
    let t = circular(&disk(10.0), &p).expect("a legal hole");
    let named = t.notes.iter().any(|n| n.contains("lifted") && n.contains("uncut stock with the full tool width"));
    assert!(named, "the lift between the rings is named: {:?}", t.notes);
    assert!(low_traverses(&t).is_empty(), "every traverse must ride over the stock");
    let warns = judge(&t);
    assert!(warns.is_empty(), "the lifted links verify clean: {warns:?}");
}

/// The move indices of the axial plunges between two rings of one level:
/// the re-entries after a lifted flat ring link.
fn lifted_link_plunges(path: &Toolpath) -> Vec<usize> {
    let mut out = Vec::new();
    for (_, arcs) in ring_arcs_by_level(path) {
        let (rings, _) = arcs.as_chunks::<2>();
        for pair in rings.windows(2) {
            let from = pair[0][1].0 + 1;
            for (i, m) in path.moves[from..pair[1][0].0].iter().enumerate() {
                if m.kind == MoveKind::Plunge && m.to.z < m.from.z {
                    out.push(from + i);
                }
            }
        }
    }
    out
}

/// #5581: the plunge that replaces the selected Helix or Ramp after a lifted
/// flat ring link, where it enters a column no earlier cut cleared, is a
/// stand-in entry into uncut stock: the op warns once and counts each one,
/// never a note only.
#[test]
fn a_lifted_circular_ring_link_plunging_into_stock_warns() {
    for entry in [Entry3D::Helix, Entry3D::Ramp] {
        for pass_start in [PassStart::Auto, PassStart::Inside, PassStart::Outside] {
            for fraction in [0.95, 1.0] {
                let mut p = params(entry, Links::PLANAR, false);
                p.pass_start = pass_start;
                p.stepover = fraction * R_TOOL;
                let path = circular(&disk(10.0), &p).expect("a legal hole");
                let case = format!("{entry:?}/{pass_start:?}/{fraction}");
                let into_stock = lifted_link_plunges(&path)
                    .into_iter()
                    .filter(|&i| {
                        let m = &path.moves[i];
                        into_solid_at(&path.moves[..i], Point2::new(m.to.x, m.to.y), m.to.z, TOP, R_TOOL)
                    })
                    .count();
                assert!(into_stock > 0, "{case}: the fixture must plunge into uncut stock");
                let at = path.moves.iter().position(|m| m.kind != MoveKind::Rapid).unwrap_or(0);
                assert_eq!(
                    entry_warnings(&path, false),
                    vec![Warning::EntryStandIn { at, entries: into_stock }],
                    "{case}: {:?}",
                    path.notes
                );
            }
        }
    }
}

/// #5581: a tool that is not centre-cutting never takes that plunge: the
/// lifted ring links re-enter by a named helix, so no note names a plunge
/// and no stand-in entry is warned.
#[test]
fn a_non_centre_cutting_tool_never_plunges_at_a_lifted_ring_link() {
    for entry in [Entry3D::Helix, Entry3D::Ramp] {
        for fraction in [0.95, 1.0] {
            let mut links = Links::PLANAR;
            links.approach.center_cutting = false;
            let mut p = params(entry, links, false);
            p.stepover = fraction * R_TOOL;
            let case = format!("{entry:?}/{fraction}");
            let path = circular(&disk(10.0), &p).expect("a legal hole");
            let helix = path.notes.iter().any(|n| n.contains("not centre-cutting") && n.ends_with("helix entry instead"));
            assert!(helix, "{case}: the lifted links re-enter by a named helix: {:?}", path.notes);
            assert_eq!(lifted_link_plunges(&path), Vec::<usize>::new(), "{case}: no plunge between rings");
            let named = path.notes.iter().filter(|n| n.contains("plunged into material at the plunge feed")).count();
            assert_eq!(named, 0, "{case}: no lifted ring link names a plunge: {:?}", path.notes);
            assert_eq!(entry_warnings(&path, false), Vec::new(), "{case}: no stand-in entry is warned");
        }
    }
}

/// Each axial re-entry after a lifted flat ring link names the substitute.
#[test]
fn lifted_circular_ring_links_name_each_substitute_entry() {
    for entry in [Entry3D::Helix, Entry3D::Ramp] {
        for pass_start in [PassStart::Auto, PassStart::Inside, PassStart::Outside] {
            for fraction in [0.95, 1.0] {
                let mut p = params(entry, Links::PLANAR, false);
                p.pass_start = pass_start;
                p.stepover = fraction * R_TOOL;
                let path = circular(&disk(10.0), &p).expect("a legal hole");
                let mut plunges = 0;
                for (_, arcs) in ring_arcs_by_level(&path) {
                    let (rings, remainder) = arcs.as_chunks::<2>();
                    assert!(remainder.is_empty(), "each ring has two half-turns");
                    for pair in rings.windows(2) {
                        let between = &path.moves[pair[0][1].0 + 1..pair[1][0].0];
                        for m in between.iter().filter(|m| {
                            m.kind == MoveKind::Plunge && m.to.z < m.from.z
                        }) {
                            plunges += 1;
                            let site = format!(
                                "lifted Circular ring link at ({:.3}, {:.3}), Z {:.3}",
                                m.to.x, m.to.y, m.to.z,
                            );
                            let note = format!("{site} - used Plunge in place of {entry:?}");
                            assert!(path.notes.iter().any(|n| n.contains(&note)), "{pass_start:?}/{fraction}: {note}");
                        }
                    }
                }
                assert!(plunges > 0, "{entry:?}/{pass_start:?}/{fraction}: the fixture must exercise the fallback");
                assert!(judge(&path).is_empty(), "{entry:?}/{pass_start:?}/{fraction}: the path must verify clean");
            }
        }
    }
}

/// Unit XY tangent of a move at its start (`at_start = true`) or end (`false`).
fn move_xy_tangent(m: &Move, at_start: bool) -> Option<Point2> {
    if let Some(arc) = m.arc {
        let p = if at_start { m.from } else { m.to };
        let (dx, dy) = (p.x - arc.center.x, p.y - arc.center.y);
        let r = dx.hypot(dy);
        if r <= 1e-12 {
            return None;
        }
        return Some(if arc.ccw {
            Point2::new(-dy / r, dx / r)
        } else {
            Point2::new(dy / r, -dx / r)
        });
    }
    let (dx, dy) = (m.to.x - m.from.x, m.to.y - m.from.y);
    let len = dx.hypot(dy);
    (len > 1e-12).then_some(Point2::new(dx / len, dy / len))
}

/// #5872 repro parameters: R15 pocket, D12 end mill (rc=9), 4 mm stepover
/// (rings 9, 5, 1), 3 mm stepdown from Z20 to Z14, helix radius 2.
fn issue_5872_params(center: Point2, pass_start: PassStart, climb: bool, entry: Entry3D) -> CircularParams {
    CircularParams {
        pass_start,
        links: Links::PLANAR,
        center,
        radius: 15.0,
        vault: false,
        bottom_z: 14.0,
        top_z: 20.0,
        tool_diameter: 12.0,
        stock_to_leave: 0.0,
        stepover: 4.0,
        stepdown: 3.0,
        clearance_z: 40.0,
        retract_z: Some(25.0),
        feed: 1000.0,
        plunge_feed: 300.0,
        climb,
        entry,
        helix_radius: 2.0,
    }
}

fn verify_5872(path: &Toolpath, center: Point2) -> Vec<Warning> {
    let pts: Vec<Point2> = (0..256)
        .map(|k| {
            let t = 2.0 * PI * f64::from(k) / 256.0;
            Point2::new(center.x + 15.0 * t.cos(), center.y + 15.0 * t.sin())
        })
        .collect();
    let region = Region::new(vec![Loop::new(pts).unwrap()]).unwrap();
    let sq = |x: f64, y: f64| Point2::new(center.x + x, center.y + y);
    let stock = Region::new(vec![Loop::new(vec![sq(-30.0, -30.0), sq(30.0, -30.0), sq(30.0, 30.0), sq(-30.0, 30.0)]).unwrap()]).unwrap();
    let tool = ToolGeom {
        radius: 6.0,
        nose_radius: 0.0,
        flute_len: 26.0,
        shank_radius: 6.0,
        shank_len: 24.0,
        holder_radius: 20.0,
        holder_len: 60.0,
    };
    verify(
        path,
        &VerifyContext {
            region: &region,
            stock: Some(&stock),
            model: None,
            tool: &tool,
            cutter: None,
            mode: Mode::Area,
            stock_top_z: 20.0,
            clearance_z: 40.0,
            stock_to_leave: 0.0,
            gouge_tol: 0.01,
            z_tol: 1e-6,
            finish_tol: None,
            fixtures: &[],
            spindle: None,
            ..Default::default()
        },
    )
}

/// #5872: every in-level link in flat Circular (helix to first ring, and
/// ring to ring) is tangent at both ends with no straight radial step,
/// stays monotonically inside the band between the two rings, and passes
/// verify without crossings.
#[test]
fn circular_flat_links_are_tangent_arcs_with_no_corners_or_reversals() {
    let center = Point2::new(14.0, 0.0);
    for pass_start in [PassStart::Outside, PassStart::Inside, PassStart::Auto] {
        for climb in [true, false] {
            for entry in [Entry3D::Helix, Entry3D::Plunge, Entry3D::Ramp] {
                let p = issue_5872_params(center, pass_start, climb, entry);
                let path = circular(&disk(15.0), &p).expect("a legal circular pocket");
                let case = format!("{pass_start:?}/climb={climb}/{entry:?}");
                assert!(verify_5872(&path, center).is_empty(), "{case}: verify warnings");
                assert!(
                    camcraft_motion::verify::crossed_pairs(&path, 0.01).is_empty(),
                    "{case}: crossings at 0.01"
                );
                assert!(
                    camcraft_motion::verify::crossed_pairs(&path, 0.001).is_empty(),
                    "{case}: crossings at 0.001"
                );
                // Inspect each cut level (Z17 and Z14).
                for z in [17.0, 14.0] {
                    let level_feeds: Vec<usize> = path
                        .moves
                        .iter()
                        .enumerate()
                        .filter(|(_, m)| {
                            m.kind == MoveKind::Feed
                                && (m.from.z - z).abs() < 1e-9
                                && (m.to.z - z).abs() < 1e-9
                        })
                        .map(|(i, _)| i)
                        .collect();
                    assert!(!level_feeds.is_empty(), "{case} Z{z}: expected planar feeds");
                    // No straight radial feeds between rings at cut depth.
                    // (For Plunge off the wall, a dive link before the first ring is allowed;
                    // for Ramp with KeepDown level links, the final level link after the last ring
                    // returns to ring 0 over the already-cut floor.)
                    let ring_indices: Vec<usize> = level_feeds
                        .iter()
                        .copied()
                        .filter(|&i| {
                            path.moves[i].arc.is_some_and(|a| {
                                (a.center.x - center.x).hypot(a.center.y - center.y) < 1e-6
                            })
                        })
                        .collect();
                    let first_ring_idx = *ring_indices.first().expect("first ring arc");
                    let last_ring_idx = *ring_indices.last().expect("last ring arc");
                    for &i in &level_feeds {
                        if i > last_ring_idx {
                            continue;
                        }
                        if entry == Entry3D::Plunge && i < first_ring_idx {
                            continue;
                        }
                        let m = &path.moves[i];
                        let arc = m.arc.unwrap_or_else(|| {
                            panic!("{case} Z{z}: straight feed at move {i} instead of tangent arc: {m:?}")
                        });
                        // Every link arc (center off the pocket axis) must stay monotonically
                        // inside the radial band [min(r_from, r_to), max(r_from, r_to)].
                        if (arc.center.x - center.x).hypot(arc.center.y - center.y) >= 1e-6 {
                            let r_from = (m.from.x - center.x).hypot(m.from.y - center.y);
                            let r_to = (m.to.x - center.x).hypot(m.to.y - center.y);
                            let (r_lo, r_hi) = (r_from.min(r_to), r_from.max(r_to));
                            let mut prev_r = r_from;
                            for (_, q) in m.chords(0.01) {
                                let rq = (q.x - center.x).hypot(q.y - center.y);
                                assert!(
                                    rq >= r_lo - 1e-5 && rq <= r_hi + 1e-5,
                                    "{case} Z{z} move {i}: link arc left band [{r_lo:.4}, {r_hi:.4}] at r={rq:.4}"
                                );
                                if r_to > r_from {
                                    assert!(rq >= prev_r - 1e-6, "{case} Z{z} move {i}: non-monotonic outward {prev_r} -> {rq}");
                                } else {
                                    assert!(rq <= prev_r + 1e-6, "{case} Z{z} move {i}: non-monotonic inward {prev_r} -> {rq}");
                                }
                                prev_r = rq;
                            }
                        }
                    }
                    // Every consecutive pair of XY moves from the last helix turn through the last ring
                    // must be tangent (dot >= 0.9999, no corners or 180-degree reversals).
                    let start_idx = if entry == Entry3D::Helix {
                        let first_planar = level_feeds[0];
                        assert!(first_planar > 0, "{case} Z{z}: expected helix before planar moves");
                        first_planar - 1
                    } else {
                        first_ring_idx
                    };
                    for i in start_idx..last_ring_idx {
                        let (m0, m1) = (&path.moves[i], &path.moves[i + 1]);
                        if m0.kind != MoveKind::Feed || m1.kind != MoveKind::Feed {
                            continue;
                        }
                        let t0 = move_xy_tangent(m0, false).expect("m0 tangent");
                        let t1 = move_xy_tangent(m1, true).expect("m1 tangent");
                        let dot = t0.x * t1.x + t0.y * t1.y;
                        assert!(
                            dot > 0.9999,
                            "{case} Z{z}: corner between move {i} and {}: dot={dot:.6} ({:.2} deg)\n  m0={m0:?}\n  m1={m1:?}",
                            i + 1,
                            dot.clamp(-1.0, 1.0).acos().to_degrees()
                        );
                    }
                }
            }
        }
    }
}
