//! #3325: the flat Circular's start and exit picks. A pick is a ray from
//! the circle's centre. The first ring of the pass order starts on the
//! start ray, the last ring cuts its full turn and runs on to the exit
//! ray, and a pick that is not a ray inside the circle is refused by name.
//! No pick is the plain path, byte for byte.
//!
//! Provenance: our own tests over polar angle about a centre and standard
//! circular interpolation (RS-274 G2/G3); no vendor material consulted.
//!
//! Gate map: covers camcraft_motion::machining2d (circular, circular_picks).

use camcraft_motion::cl::{MoveKind, Toolpath, text::to_text};
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::machining2d::{CircularParams, CircularPicks, PassStart, circular, circular_picked};

const C: Point2 = Point2 { x: 5.0, y: -3.0 };

fn region() -> Region {
    let sq = |x, y| Point2::new(C.x + x, C.y + y);
    Region::new(vec![Loop::new(vec![sq(-12.0, -12.0), sq(12.0, -12.0), sq(12.0, 12.0), sq(-12.0, 12.0)]).unwrap()]).unwrap()
}

/// A 10 mm radius disk, a 6 mm cutter, a 2 mm stepover: the cutter-centre
/// rings stand at 7, 5, 3 and 1 mm, in one 2 mm level.
fn params(start: PassStart, climb: bool) -> CircularParams {
    CircularParams {
        pass_start: start,
        links: camcraft_motion::links::Links::PLANAR,
        center: C,
        radius: 10.0,
        vault: false,
        bottom_z: -2.0,
        top_z: 0.0,
        tool_diameter: 6.0,
        stock_to_leave: 0.0,
        stepover: 2.0,
        stepdown: 2.0,
        clearance_z: 5.0,
        retract_z: None,
        feed: 500.0,
        plunge_feed: 250.0,
        climb,
        entry: camcraft_motion::entry::Entry3D::Plunge,
        helix_radius: 1.0,
    }
}

fn at(angle_deg: f64, rho: f64) -> Point2 {
    let t = angle_deg.to_radians();
    Point2::new(C.x + rho * t.cos(), C.y + rho * t.sin())
}

fn picks(start: Option<Point2>, exit: Option<Point2>) -> CircularPicks {
    CircularPicks { start, exit, z_unread: false }
}

fn cut(p: &CircularParams, k: &CircularPicks) -> Toolpath {
    circular_picked(&region(), p, k).expect("a legal Circular")
}

/// The polar angle of a point about the centre, degrees in [0, 360).
fn angle(x: f64, y: f64) -> f64 {
    (y - C.y).atan2(x - C.x).to_degrees().rem_euclid(360.0)
}

/// Is `a` within `tol` degrees of `b`, round the turn?
fn near(a: f64, b: f64, tol: f64) -> bool {
    let d = (a - b).rem_euclid(360.0);
    d.min(360.0 - d) <= tol
}

fn feeds(t: &Toolpath) -> Vec<&camcraft_motion::cl::Move> {
    t.moves.iter().filter(|m| m.kind == MoveKind::Feed && m.arc.is_some()).collect()
}

fn why(r: Result<Toolpath, camcraft_motion::machining2d::GenError>) -> String {
    match r {
        Ok(_) => panic!("a pick that cannot be kept was cut"),
        Err(e) => e.to_string(),
    }
}

/// One grid step (360 / 512 degrees) and a margin.
const SEAT_TOL: f64 = 0.5;

#[test]
fn no_pick_is_the_plain_path_to_the_byte() {
    for start in [PassStart::Auto, PassStart::Inside, PassStart::Outside] {
        for climb in [true, false] {
            let p = params(start, climb);
            let plain = circular(&region(), &p).unwrap();
            let none = circular_picked(&region(), &p, &CircularPicks::default()).unwrap();
            assert_eq!(to_text(&plain).unwrap(), to_text(&none).unwrap(), "{start:?} climb {climb}");
        }
    }
}

#[test]
fn the_start_pick_seats_the_first_ring_on_its_ray() {
    for climb in [true, false] {
        // Inside first: the ring of radius 1 cuts first.
        let p = params(PassStart::Inside, climb);
        let t = cut(&p, &picks(Some(at(90.0, 1.0)), None));
        let first = feeds(&t)[0];
        let (rho, a) = ((first.from.x - C.x).hypot(first.from.y - C.y), angle(first.from.x, first.from.y));
        assert!((rho - 1.0).abs() < 1e-6, "climb {climb}: first ring radius {rho}");
        assert!(near(a, 90.0, SEAT_TOL), "climb {climb}: first ring starts at {a}");
        // The next ring starts on the opposite ray, for the tangent link.
        let second = feeds(&t).into_iter().find(|m| ((m.from.x - C.x).hypot(m.from.y - C.y) - 3.0).abs() < 1e-6).unwrap();
        assert!(near(angle(second.from.x, second.from.y), 270.0, SEAT_TOL), "climb {climb}");
    }
}

#[test]
fn the_last_ring_runs_on_to_the_exit_ray() {
    for climb in [true, false] {
        // Outside first: the ring of radius 1 is the last.
        let p = params(PassStart::Outside, climb);
        let t = cut(&p, &picks(Some(at(0.0, 5.0)), Some(at(135.0, 2.0))));
        let end = t.moves.iter().rev().find(|m| m.kind == MoveKind::Feed).unwrap();
        let rho = (end.to.x - C.x).hypot(end.to.y - C.y);
        assert!((rho - 1.0).abs() < 1e-6, "climb {climb}: the last cut ends on ring {rho}");
        assert!(near(angle(end.to.x, end.to.y), 135.0, SEAT_TOL), "climb {climb}: ends at {}", angle(end.to.x, end.to.y));
        // The run-on goes the way of the cut: it never doubles back.
        assert_eq!(end.arc.map(|a| a.ccw), Some(climb));
    }
}

#[test]
fn an_exit_on_the_ray_where_the_last_ring_ends_adds_no_arc() {
    for climb in [true, false] {
        let p = params(PassStart::Outside, climb);
        // Rings 7, 5, 3, 1 from the start ray at 0 deg: the 4th ring starts on 180.
        let a = cut(&p, &picks(Some(at(0.0, 5.0)), None));
        let b = cut(&p, &picks(Some(at(0.0, 5.0)), Some(at(180.0, 4.0))));
        assert_eq!(to_text(&a).unwrap(), to_text(&b).unwrap(), "climb {climb}");
    }
}

#[test]
fn an_exit_alone_keeps_the_automatic_start_and_runs_on() {
    let p = params(PassStart::Outside, true);
    let plain = cut(&p, &CircularPicks::default());
    let t = cut(&p, &picks(None, Some(at(270.0, 3.0))));
    assert_eq!(feeds(&plain)[0].from, feeds(&t)[0].from, "the start is the automatic one");
    let end = t.moves.iter().rev().find(|m| m.kind == MoveKind::Feed).unwrap();
    assert!(near(angle(end.to.x, end.to.y), 270.0, SEAT_TOL));
}

#[test]
fn no_cut_leaves_the_cutter_centre_disk() {
    for climb in [true, false] {
        let p = params(PassStart::Inside, climb);
        let t = cut(&p, &picks(Some(at(37.0, 4.0)), Some(at(211.0, 9.0))));
        for m in feeds(&t) {
            for q in [m.from, m.to] {
                assert!((q.x - C.x).hypot(q.y - C.y) <= 7.0 + 1e-6, "climb {climb}: a cut leaves the disk");
            }
        }
    }
}

#[test]
fn the_picked_path_is_pinned() {
    let p = params(PassStart::Inside, true);
    let t = cut(&p, &picks(Some(at(60.0, 4.0)), Some(at(200.0, 4.0))));
    let text = to_text(&t).expect("a valid CL text form");
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/circular_start_exit.cl");
    if std::env::var_os("WRITE_GOLDEN").is_some() {
        std::fs::write(&file, text).expect("cannot write the golden CL file");
        return;
    }
    let want = std::fs::read_to_string(&file).unwrap_or_else(|e| panic!("cannot read golden {}: {e}", file.display()));
    assert_eq!(want.replace("\r\n", "\n"), text, "golden {} is stale", file.display());
}

#[test]
fn an_unfit_pick_is_refused_by_name() {
    let p = params(PassStart::Inside, true);
    for role in [0, 1] {
        let put = |q: Point2| if role == 0 { picks(Some(q), None) } else { picks(None, Some(q)) };
        let word = if role == 0 { "start" } else { "exit" };
        let at_centre = why(circular_picked(&region(), &p, &put(C)));
        assert!(at_centre.contains(word) && at_centre.contains("centre"), "{at_centre}");
        let outside = why(circular_picked(&region(), &p, &put(at(10.0, 10.5))));
        assert!(outside.contains(word) && outside.contains("outside the circle"), "{outside}");
        let bad = why(circular_picked(&region(), &p, &put(Point2::new(f64::NAN, 0.0))));
        assert!(bad.contains(word) && bad.contains("finite"), "{bad}");
    }
    // A pick on the rim is inside the circle.
    cut(&p, &picks(Some(at(45.0, 10.0)), None));
}

#[test]
fn a_vault_circular_refuses_a_pick_by_name() {
    let mut p = params(PassStart::Inside, true);
    p.vault = true;
    let r = why(circular_picked(&region(), &p, &picks(Some(at(0.0, 5.0)), None)));
    assert!(r.contains("vault Circular"), "{r}");
    // No pick on a vault Circular is the plain path.
    assert!(circular_picked(&region(), &p, &CircularPicks::default()).is_ok());
}
