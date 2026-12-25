//! #3756: Bore's rings ride the shared circle ring set (#3755): the cut
//! posts as exact G2/G3 half-turn arcs at the ring radii (the #1558
//! law, never a fixed 256-chord polygon), and the rings of one level
//! are linked at depth by the ring law (#3747/#5872) - no lift between
//! the rings of a level; a lift happens only where the link cannot be
//! proved, and the tally names the reason on the path.
//!
//! Provenance: our own tests over the kernel's circle law (standard
//! circular interpolation, RS-274 G2/G3); no vendor material consulted.
//!
//! Gate map: covers camcraft_motion::machining2d (bore, circular, ring_links).

use camcraft_motion::cl::{Move, MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::Point2;
use camcraft_motion::links::{Link, Links};
use camcraft_motion::machining2d::{BoreHole, BoreParams, bore};

const C: Point2 = Point2 { x: 5.0, y: 5.0 };

/// One blind Ø20 hole at (5, 5), top 0, floor -4, a Ø6 square end mill,
/// one level (the 8 mm stepdown covers the 4 mm depth in one step),
/// plunge entry: three rings at 7/3, 14/3 and 7 mm (rc = 10 - 3 = 7,
/// step = 0.8 * 3 = 2.4, count = ceil(7 / 2.4) = 3).
fn params() -> BoreParams {
    BoreParams {
        holes: vec![BoreHole {
            xy: C,
            radius: 10.0,
            top_z: 0.0,
            floor_z: -4.0,
            through: false,
            stepped: false,
        }],
        tool_diameter: 6.0,
        corner_radius: 0.0,
        stock_to_leave: 0.0,
        stepdown: 8.0,
        through_allowance: 0.0,
        clearance_z: 5.0,
        retract_z: None,
        feed: 500.0,
        plunge_feed: 250.0,
        climb: true,
        tolerance: 0.01,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        links: Links::PLANAR,
        strategy: Default::default(),
    }
}

/// The ring radii of the one level, innermost to the wall.
const RING_RADII: [f64; 3] = [7.0 / 3.0, 14.0 / 3.0, 7.0];

/// The level's plane: the single cut level of the fixture.
const Z: f64 = -4.0;

fn path() -> Toolpath {
    bore(&params()).expect("a legal bore")
}

fn rad(m: &Move, q: camcraft_motion::geometry::Point3) -> f64 {
    let c = m.arc.map_or(C, |a| a.center);
    (q.x - c.x).hypot(q.y - c.y)
}

/// #3756, first pin: a bore with 3 rings has 0 lifts between rings on
/// one level. Between the level's first and last planar feed every move
/// stays at the level's Z - the ring arcs and the ring-law link arcs are
/// planar feeds; a lift (a retract, a hop, a clearance climb) posts a
/// move whose end stands above the plane.
#[test]
fn bore_rings_link_at_depth() {
    let t = path();
    let idx: Vec<usize> = t
        .moves
        .iter()
        .enumerate()
        .filter(|(_, m)| {
            m.kind == MoveKind::Feed && (m.from.z - Z).abs() < 1e-9 && (m.to.z - Z).abs() < 1e-9
        })
        .map(|(i, _)| i)
        .collect();
    assert!(idx.len() >= 2, "the level's rings feed at Z {Z}: {:?}", t.moves);
    let (lo, hi) = (*idx.first().expect("non-empty"), *idx.last().expect("non-empty"));
    for m in &t.moves[lo..=hi] {
        assert!(
            m.to.z <= Z + 1e-9,
            "a lift between the rings of the level at Z {Z}: {m:?}"
        );
    }
    // A lift that the ring law cannot prove is named on the path; none
    // is proved-away here, so no lift note stands.
    assert!(
        t.notes.iter().all(|n| !n.starts_with("link: the tool lifted")),
        "no link lifted: {:?}",
        t.notes
    );
}

/// #3756, second pin: the posted rings are G2/G3 arcs at the same radii
/// as before - two exact half-turns about the hole centre per ring (the
/// shared `ring_walk`, as Circular #1558/#3755), never the fixed
/// 256-chord polygon; the rings join at depth by the ring law's tangent
/// link arcs, planar and in the climb sense.
#[test]
fn bore_rings_are_arcs() {
    for climb in [true, false] {
        let mut p = params();
        p.climb = climb;
        let t = bore(&p).expect("a legal bore");
        let ring_arcs: Vec<&Move> = t
            .moves
            .iter()
            .filter(|m| m.arc.is_some_and(|a| (a.center.x - C.x).hypot(a.center.y - C.y) < 1e-9))
            .collect();
        // 3 rings x 2 half-turns, one level.
        assert_eq!(ring_arcs.len(), 6, "climb {climb}: {:?}", ring_arcs);
        for m in &ring_arcs {
            let a = m.arc.expect("arc");
            assert_eq!(m.kind, MoveKind::Feed);
            // Old travel: CCW for climb, CW otherwise.
            assert_eq!(a.ccw, climb, "direction");
            let (r0, r1) = (rad(m, m.from), rad(m, m.to));
            assert!((r0 - r1).abs() < 2e-6, "endpoints on one circle: {r0} {r1}");
            assert!(
                RING_RADII.iter().any(|&q| (r0 - q).abs() < 2e-6),
                "ring radius {r0}, expected one of {RING_RADII:?}"
            );
            assert!(m.from.z == m.to.z && (m.from.z - Z).abs() < 1e-9, "a ring is planar");
            // A half turn: the endpoints stand diametrically opposite.
            let d = (m.to.x - m.from.x).hypot(m.to.y - m.from.y);
            assert!((d - 2.0 * r0).abs() < 4e-6, "half turn: chord {d} on radius {r0}");
        }
        // The two ring-to-ring links are tangent arcs at depth (#5872):
        // planar feeds about a centre off the hole axis.
        let link_arcs: Vec<&Move> = t
            .moves
            .iter()
            .filter(|m| {
                m.kind == MoveKind::Feed
                    && m.arc.is_some_and(|a| (a.center.x - C.x).hypot(a.center.y - C.y) >= 1e-9)
                    && (m.from.z - Z).abs() < 1e-9
                    && (m.to.z - Z).abs() < 1e-9
            })
            .collect();
        assert_eq!(link_arcs.len(), 2, "climb {climb}: the two links are arcs at depth");
        for m in &link_arcs {
            let a = m.arc.expect("link arc");
            assert_eq!(a.ccw, climb, "link direction");
        }
    }
}
// #7576 (review): the ring law on a multi-level KeepDown bore. The
// level return of a ring Bore is a feed link at depth of a ring plan;
// the ring law proves it only when it meets no ring of its level. A
// return that would cross a ring is refused by name and the tool lifts
// (#6797 precedent); no feed at depth crosses a ring of the hole. Pinned
// at an even and an odd ring count, in climb and conventional.

/// A two-level ring Bore with KeepDown links: floor -8, stepdown 4, so
/// the levels are -4 and -8 and one KeepDown level return runs. The
/// wall radius is `hole_radius - 3` (the tool radius); the ring count
/// is `ceil(rc / 2.4)` (the step is 0.8 * 3).
fn keep_down(hole_radius: f64, climb: bool, helix_radius: f64) -> BoreParams {
    BoreParams {
        holes: vec![BoreHole {
            xy: C,
            radius: hole_radius,
            top_z: 0.0,
            floor_z: -8.0,
            through: false,
            stepped: false,
        }],
        tool_diameter: 6.0,
        corner_radius: 0.0,
        stock_to_leave: 0.0,
        stepdown: 4.0,
        through_allowance: 0.0,
        clearance_z: 5.0,
        retract_z: None,
        feed: 500.0,
        plunge_feed: 250.0,
        climb,
        tolerance: 0.01,
        entry: Entry3D::Plunge,
        helix_radius,
        links: Links { level: Link::KeepDown, pass: Link::KeepDown, ..Links::PLANAR },
        strategy: Default::default(),
    }
}

/// Does the segment `from -> to` meet the circle of radius `rho` about
/// `c` away from the segment's own ends? An end standing on the circle
/// is the link's own departure or arrival, never a crossing; a proper
/// crossing (one end outside, the other inside) or a dip to the circle
/// between the ends meets it.
fn chord_meets_ring(m: &Move, c: Point2, rho: f64) -> bool {
    const EPS: f64 = 1e-6;
    let f0 = (m.from.x - c.x).hypot(m.from.y - c.y) - rho;
    let f1 = (m.to.x - c.x).hypot(m.to.y - c.y) - rho;
    if (f0 > EPS && f1 < -EPS) || (f0 < -EPS && f1 > EPS) {
        return true;
    }
    // The closest point of the segment to `c`, for the dip case.
    let (dx, dy) = (m.to.x - m.from.x, m.to.y - m.from.y);
    let l2 = dx * dx + dy * dy;
    if l2 <= 0.0 {
        return false;
    }
    let t = (((c.x - m.from.x) * dx + (c.y - m.from.y) * dy) / l2).clamp(0.0, 1.0);
    let qx = m.from.x + t * dx - c.x;
    let qy = m.from.y + t * dy - c.y;
    f0 > EPS && f1 > EPS && qx.hypot(qy) < rho - EPS
}

#[test]
fn a_keep_down_bore_lifts_where_a_return_would_cross_a_ring() {
    for (radius, climb) in [(12.0f64, true), (12.0, false), (10.2, true), (10.2, false)] {
        let rc = radius - 3.0;
        let count = (rc / 2.4).ceil() as usize;
        let rings: Vec<f64> = (0..count).map(|j| rc - rc / count as f64 * j as f64).collect();
        let t = bore(&keep_down(radius, climb, 1.0)).expect("a legal bore");
        // The ring law's refusal is named on the path.
        assert!(
            t.notes
                .iter()
                .any(|n| n.starts_with("link: the tool lifted") && n.contains("crossed the rings of the hole")),
            "radius {radius} climb {climb}: the ring-law lift is named: {:?}",
            t.notes
        );
        // No feed at depth crosses a ring of the hole: a straight feed
        // meets no ring circle away from its own ends, and an arc feed
        // stays inside the wall disc.
        for m in &t.moves {
            if m.kind != MoveKind::Feed || m.to.z > -1e-9 {
                continue;
            }
            if let Some(a) = m.arc {
                for q in [m.from, m.to] {
                    assert!(
                        (q.x - C.x).hypot(q.y - C.y) <= rc + 1e-6,
                        "radius {radius} climb {climb}: the arc feed stands outside the wall: {m:?}"
                    );
                }
                let _ = a;
            } else {
                for &rho in &rings {
                    assert!(
                        !chord_meets_ring(m, C, rho),
                        "radius {radius} climb {climb}: a straight feed at depth crosses the ring {rho}: {m:?}"
                    );
                }
            }
        }
    }
}

// #7576 (audit 7858490629): the certification disc radius has a pin of
// its own. Every cutter-centre point of a bore stays within the disc
// `rc` about the hole centre. With the disc grown (`disk(h.xy, rc *
// 1.5)`), no earlier test went red and the path cut into the finished
// wall; this pin is red under that mutation.

/// The worst signed distance outside the disc of radius `rc` about `C`
/// over every sampled feed point: the ends of a line (its distance from
/// `C` is convex, so an end attains the max) and 128 samples of an arc.
fn feed_worst_outside(t: &Toolpath, rc: f64) -> f64 {
    const K: usize = 128;
    let mut worst = f64::NEG_INFINITY;
    for m in &t.moves {
        if m.kind != MoveKind::Feed {
            continue;
        }
        match m.arc {
            Some(a) => {
                let r = (m.from.x - a.center.x).hypot(m.from.y - a.center.y);
                let a0 = (m.from.y - a.center.y).atan2(m.from.x - a.center.x);
                let a1 = (m.to.y - a.center.y).atan2(m.to.x - a.center.x);
                let mut sweep = a1 - a0;
                let tau = std::f64::consts::TAU;
                if a.ccw {
                    if sweep < 0.0 {
                        sweep += tau;
                    }
                } else if sweep > 0.0 {
                    sweep -= tau;
                }
                for i in 0..=K {
                    let ang = a0 + sweep * (i as f64 / K as f64);
                    let qx = a.center.x + r * ang.cos();
                    let qy = a.center.y + r * ang.sin();
                    worst = worst.max((qx - C.x).hypot(qy - C.y) - rc);
                }
            }
            None => {
                for q in [m.from, m.to] {
                    worst = worst.max((q.x - C.x).hypot(q.y - C.y) - rc);
                }
            }
        }
    }
    worst
}

/// One legal bore over the grid axes of the audit's probe: hole radius,
/// tool diameter, stock to leave, through, climb, helix entry and
/// KeepDown links.
fn cert_case(
    radius: f64,
    tool: f64,
    leave: f64,
    through: bool,
    climb: bool,
    helix: bool,
    keep: bool,
) -> BoreParams {
    BoreParams {
        holes: vec![BoreHole {
            xy: C,
            radius,
            top_z: 0.0,
            floor_z: -8.0,
            through,
            stepped: false,
        }],
        tool_diameter: tool,
        corner_radius: 0.0,
        stock_to_leave: leave,
        stepdown: 4.0,
        through_allowance: 0.5,
        clearance_z: 5.0,
        retract_z: None,
        feed: 500.0,
        plunge_feed: 250.0,
        climb,
        tolerance: 0.01,
        entry: if helix { Entry3D::Helix } else { Entry3D::Plunge },
        helix_radius: 1.0,
        links: if keep {
            Links {
                level: Link::KeepDown,
                pass: Link::KeepDown,
                ..Links::PLANAR
            }
        } else {
            Links::PLANAR
        },
        strategy: Default::default(),
    }
}

/// #7576 audit pin: every bore centre point within rc. The first case is
/// the audit's red case under the `rc * 1.5` mutation (a helix entry on
/// a near-full tool: rc = 1 mm); the others hold the invariant on the
/// rest of the probe grid - through, KeepDown, conventional, leave.
#[test]
fn every_bore_centre_point_stays_within_rc() {
    // name, radius, tool, leave, through, climb, helix, keep
    let cases = [
        ("helix r5 t8 climb", 5.0, 8.0, 0.0, false, true, true, false),
        ("helix r5 t8 conventional", 5.0, 8.0, 0.0, false, false, true, false),
        ("helix r12 t6 leave 0.2 through KeepDown", 12.0, 6.0, 0.2, true, true, true, true),
        ("plunge r12 t6 KeepDown", 12.0, 6.0, 0.0, false, true, false, true),
        ("plunge r8 t3 PLANAR", 8.0, 3.0, 0.0, false, true, false, false),
    ];
    for (name, radius, tool, leave, through, climb, helix, keep) in cases {
        let rc = radius - (tool * 0.5 + leave);
        let t = bore(&cert_case(radius, tool, leave, through, climb, helix, keep))
            .expect("a legal bore");
        let worst = feed_worst_outside(&t, rc);
        assert!(
            worst <= 1e-6,
            "case {name}: a cutter-centre point stands {:.6} mm outside the certification disc rc = {rc}",
            worst
        );
    }
}

/// #7576 (review), SHOULD-FIX: a Bore whose helix entry radius is
/// larger than the wall ring's radius. The plan's disc - the certified
/// area and the link disc alike - is the wall radius; every feed point
/// of the posted path stays inside it, the arcs bounded by their own
/// centre and radius.
#[test]
fn a_large_helix_radius_keeps_every_feed_point_inside_the_wall() {
    let rc = 12.0f64 - 3.0;
    let mut p = keep_down(12.0, true, 1.0);
    p.entry = Entry3D::Helix;
    p.helix_radius = 2.0 * rc;
    let t = bore(&p).expect("a legal bore");
    for m in &t.moves {
        if m.kind != MoveKind::Feed {
            continue;
        }
        let bound = match m.arc {
            // The whole arc lies within dist(arc centre, C) + radius of
            // C; the radius is the distance from the arc centre to its
            // own end.
            Some(a) => (a.center.x - C.x).hypot(a.center.y - C.y) + (m.from.x - a.center.x).hypot(m.from.y - a.center.y),
            None => (m.from.x - C.x).hypot(m.from.y - C.y).max((m.to.x - C.x).hypot(m.to.y - C.y)),
        };
        assert!(
            bound <= rc + 1e-6,
            "a feed point stands outside the wall radius {rc}: {m:?}"
        );
    }
}
