//! #2587: the machine of the 3D playback, with no UI: the model that the
//! check judges on, posed with the tool tip at the playhead, in the stock's
//! frame, and why there is none.
//!
//! Gate map: covers camcraft-simview src/playback/machine.rs,
//! src/playback.rs, src/play_seed.rs and src/check/model.rs.
//!
//! Provenance: our own fixtures.

use camcraft_sim::geometry::Point3;
use camcraft_simview::check::args::{parse, Args, Parsed};
use camcraft_simview::play_seed::seed;
use camcraft_simview::playback::{Edge, MAX_EDGES, Playback, Rig};

use super::{at, check, program, text, tmp, tree_mch, STOCK, TOOLS};

/// The slot program on `mch` with `more` arguments.
fn args_with(name: &str, mch: &str, more: &[&str]) -> Args {
    let (nc, post) = (tmp(name, &program("")), at("assets/posts/fanuc.cps"));
    let mut raw: Vec<String> = [nc.as_str(), "--post", &post, "--machine", mch, "--stock", STOCK, "--tools", TOOLS].iter().map(|s| (*s).to_owned()).collect();
    raw.extend(more.iter().map(|s| (*s).to_owned()));
    let Ok(Parsed::Run(a)) = parse(&raw) else { panic!("the arguments parse: {raw:?}") };
    *a
}

fn rig(name: &str, g54: &str) -> Rig {
    seed(&args_with(name, &tree_mch(), &["--wcs", g54])).expect("the slot program seeds").machine.expect("a machine to draw")
}

/// How far each body moved from `a` to `b`, with its side; `None` for a
/// body that turned or changed shape.
fn moved(a: &[Edge], b: &[Edge]) -> Vec<(usize, bool, Option<Point3>)> {
    let mut out: Vec<(usize, bool, Option<Point3>)> = Vec::new();
    for (x, y) in a.iter().zip(b) {
        assert_eq!((x.body, x.head), (y.body, y.head), "the same edges in the same order");
        let d = y.from - x.from;
        let rigid = near(y.to - x.to, d);
        match out.iter_mut().find(|m| m.0 == x.body) {
            Some(m) => m.2 = m.2.filter(|have| rigid && near(*have, d)),
            None => out.push((x.body, x.head, rigid.then_some(d))),
        }
    }
    out
}

/// The centre of the lowest ends of the spindle side's edges: where the
/// spindle nose is drawn.
fn nose(edges: &[Edge]) -> Point3 {
    let ends: Vec<Point3> = edges.iter().filter(|e| e.head).flat_map(|e| [e.from, e.to]).collect();
    let z = ends.iter().map(|p| p.z).fold(f64::INFINITY, f64::min);
    let low: Vec<&Point3> = ends.iter().filter(|p| p.z - z < 1e-6).collect();
    let n = low.len() as f64;
    low.iter().fold(Point3::ZERO, |s, p| Point3::new(s.x + p.x / n, s.y + p.y / n, z))
}

fn near(a: Point3, b: Point3) -> bool {
    (a.x - b.x).abs() < 1e-9 && (a.y - b.y).abs() < 1e-9 && (a.z - b.z).abs() < 1e-9
}

#[test]
fn the_spindle_side_moves_by_the_tip_against_the_work_side() {
    let rig = rig("pose-relative.nc", "G54=0,0,50");
    let (a, b) = (Point3::new(0.0, 0.0, 10.0), Point3::new(12.0, -7.0, 3.0));
    let (at_a, at_b) = (rig.edges_at(a).expect("poses"), rig.edges_at(b).expect("poses"));
    assert_eq!(at_a.len(), at_b.len(), "the same edges at each pose");
    let bodies = moved(&at_a, &at_b);
    assert!(bodies.iter().all(|m| m.2.is_some()), "each body moves straight: {bodies:?}");
    let tip = b - a;
    // The spindle moves by the tip against the table that carries the work.
    let mut pairs = bodies.iter().filter(|h| h.1).flat_map(|h| bodies.iter().filter(|w| !w.1).map(move |w| (h, w)));
    let found = pairs.any(|(h, w)| matches!((h.2, w.2), (Some(dh), Some(dw)) if near(dh - dw, tip)));
    assert!(found, "no spindle-side body moves by {tip:?} against a work-side body: {bodies:?}");
    // The table carries X and Y on this machine, the head Z: each side moves.
    let most = |head: bool| bodies.iter().filter(|m| m.1 == head).filter_map(|m| m.2).map(|d| d.x.abs() + d.y.abs() + d.z.abs()).fold(0.0, f64::max);
    assert!(most(true) > 1.0 && most(false) > 1.0, "{bodies:?}");
}

#[test]
fn a_machine_with_an_inverted_axis_is_named_and_not_drawn() {
    // #373: `"direction": -1` on X. The playback draws the tool where the
    // program puts it and the model moves the slide the other way, so the
    // spindle would be drawn away from the tool. Until the picture says
    // which frame it shows, the machine is not drawn and the pane says why.
    let mch = std::fs::read_to_string(tree_mch()).expect("the fixture reads");
    let travel = r#""travel": { "min": -300.0, "max": 300.0 }"#;
    assert_eq!(mch.matches(travel).count(), 1, "the X travel of the fixture");
    let inverted = tmp("pose-inverted.mch", &mch.replace(travel, &format!("{travel}, \"direction\": -1")));
    let playback = Playback::new(seed(&args_with("pose-inverted.nc", &inverted, &["--wcs", "G54=0,0,50"])).expect("the program still seeds"));
    let why = match playback.machine() {
        Err(why) => why.to_owned(),
        Ok(_) => panic!("a machine with an inverted axis is drawn"),
    };
    assert!(why.contains("direction -1") && why.contains("away from the tool"), "{why}");
    assert_eq!(playback.machine_at(3, 0.5).err().as_deref(), Some(why.as_str()));
    // The stock and the tool are played as before.
    assert!(playback.tool_at(3, 0.5).is_some());
}

#[test]
fn the_machine_is_posed_at_the_work_position_plus_the_origin() {
    // One machine position, two work offsets: the same machine, seen from
    // two stock frames 30 mm apart in Z.
    let (low, high) = (rig("pose-low.nc", "G54=0,0,50"), rig("pose-high.nc", "G54=0,0,80"));
    let tip = Point3::new(5.0, 4.0, 20.0);
    let from_low = low.edges_at(tip).expect("poses");
    let from_high = high.edges_at(Point3::new(tip.x, tip.y, tip.z - 30.0)).expect("poses");
    assert_eq!(from_low.len(), from_high.len());
    for (l, h) in from_low.iter().zip(&from_high) {
        let down = |p: Point3| Point3::new(p.x, p.y, p.z - 30.0);
        assert!(near(down(l.from), h.from) && near(down(l.to), h.to) && l.head == h.head, "{l:?} against {h:?}");
    }
}

#[test]
fn the_spindle_nose_follows_the_tip_and_the_table_stands_still() {
    // The stock does not move in the picture, so the table under it does
    // not either; the spindle comes to the tool. The room of the tool
    // below the nose is not steel and is not drawn.
    let rig = rig("pose-nose.nc", "G54=100,-40,50");
    let start = rig.edges_at(Point3::ZERO).expect("poses");
    for tip in [Point3::new(0.0, 0.0, 2.0), Point3::new(-30.0, 12.0, -2.0), Point3::new(25.0, -15.0, 40.0)] {
        let edges = rig.edges_at(tip).expect("poses");
        assert!(near(nose(&edges), tip), "the nose at {:?}, the tip at {tip:?}", nose(&edges));
        let still = moved(&start, &edges).iter().any(|m| !m.1 && m.2.is_some_and(|d| near(d, Point3::ZERO)));
        assert!(still, "no work-side body stands still at {tip:?}");
    }
}

#[test]
fn the_machine_at_the_playhead_is_posed_at_the_tool() {
    let seed = seed(&args_with("pose-playhead.nc", &tree_mch(), &["--wcs", "G54=0,0,50"])).expect("seeds");
    let playback = Playback::new(seed);
    let rig = playback.machine().expect("a machine");
    for (at, frac) in [(0, 0.0), (2, 0.5), (4, 1.0), (99, 0.0)] {
        let tip = playback.tool_at(at, frac).expect("a tool").tip;
        assert_eq!(playback.machine_at(at, frac).expect("poses"), rig.edges_at(tip).expect("poses"), "move {at} at {frac}");
    }
    // Along the slot (line 11, X-30 to X30) the table moves under the tool.
    assert_ne!(playback.machine_at(3, 0.0).expect("poses"), playback.machine_at(3, 1.0).expect("poses"));
}

#[test]
fn a_machine_that_cannot_be_placed_says_why_and_the_playback_stays() {
    let refused = |name: &str, mch: &str, more: &[&str]| {
        let s = seed(&args_with(name, mch, more)).expect("the program still seeds");
        let playback = Playback::new(s);
        let why = playback.machine().err().map(str::to_owned).expect("no machine");
        assert_eq!(playback.machine_at(0, 0.0).err(), Some(why.clone()));
        why
    };
    let why = refused("pose-no-wcs.nc", &tree_mch(), &[]);
    assert!(why.contains("(--wcs)"), "{why}");
    let why = refused("pose-no-tree.nc", &at("assets/machines/3axis-vmc.mch"), &["--wcs", "G54=0,0,50"]);
    assert_eq!(why, "3axis-vmc.mch states no part tree (kinematics.default.parts): no model is generated", "the words of the check");
    let no_machine = Args { machine: None, ..args_with("pose-no-mch.nc", &tree_mch(), &["--wcs", "G54=0,0,50"]) };
    let why = Playback::new(seed(&no_machine).expect("seeds")).machine().err().map(str::to_owned);
    assert_eq!(why.as_deref(), Some("no machine file is given (--machine)"));
}

#[test]
fn the_check_still_notes_a_body_that_the_generated_model_does_not_make() {
    // `check::model::posable` is shared with the window: the check keeps
    // the notes of the generated model, and the window draws no tool room.
    let mch = std::fs::read_to_string(tree_mch()).expect("the fixture reads");
    let station = r#",
            "tool_station": { "max_tool_length": 100.0, "max_tool_diameter": 20.0 }"#;
    assert_eq!(mch.matches(station).count(), 1, "the tool station of the fixture");
    let bare = tmp("pose-no-station.mch", &mch.replace(station, ""));
    let (nc, post) = (tmp("pose-no-station.nc", &program("")), at("assets/posts/fanuc.cps"));
    let out = text(&check(&[&nc, "--post", &post, "--machine", &bare, "--stock", STOCK, "--tools", TOOLS, "--wcs", "G54=0,0,50"]));
    let note = "machine model: part head: the tool station states no max tool length and no max tool diameter; no body is generated for the tool envelope";
    assert!(out.contains(note), "{out}");
    assert!(seed(&args_with("pose-no-station-seed.nc", &bare, &["--wcs", "G54=0,0,50"])).expect("seeds").machine.is_ok());
}

/// The machine of a part tree with `heads` spindles, or why the slot
/// program has none. Only a tree with many round bodies makes a generated
/// model that reaches the cap on the edges, so that is the fixture.
fn many_heads(name: &str, heads: usize) -> Result<Rig, String> {
    let mut mch = String::from(r#"{"general": { "model": "Many heads", "vendor": "Camcraft", "kind": "mill" }, "kinematics": { "default": { "units": { "length": "mm", "angle": "degrees" }, "parts": [ { "id": "z", "name": "Z", "type": "linear", "travel": { "min": -100.0, "max": 400.0 }, "parts": [ "#);
    let list: Vec<String> = (0..heads)
        .map(|i| format!(r#"{{ "id": "h{i}", "name": "head{i}", "type": "head", "spindle": {{ "min_speed": 100.0, "max_speed": 12000.0, "body_diameter": 100.0, "body_length": 150.0 }} }}"#))
        .collect();
    mch.push_str(&list.join(","));
    mch.push_str(r#" ] } ] } }, "controller": { "post": "Fanuc", "synced_configuration": { "parts": { "Z": { "coordinate": 2, "max_normal_speed": 3000.0, "max_rapid_speed": 8000.0 } } } } }"#);
    let file = tmp(&format!("{name}.mch"), &mch);
    seed(&args_with(name, &file, &["--wcs", "G54=0,0,50"])).expect("the slot program seeds").machine
}

#[test]
fn a_model_with_more_edges_than_the_cap_is_named_and_not_drawn() {
    // A frame costs a bounded time: over the cap nothing is drawn, and the
    // pane gives the count, so that nobody looks for a machine in the picture.
    let why = match many_heads("pose-cap.nc", 250) {
        Err(why) => why,
        Ok(_) => panic!("a model of 250 spindles is under the cap"),
    };
    assert!(why.contains("the model has") && why.contains("edges, more than the") && why.contains(&MAX_EDGES.to_string()), "{why}");
    // Under the cap the same tree is drawn.
    assert!(many_heads("pose-under-cap.nc", 200).is_ok());
}

#[test]
fn a_table_slide_with_no_travel_still_holds_the_stock_still() {
    // A slide with no travel gets no body, but it moves what it carries.
    // Holding still a drawn part inside it would slide the table and draw
    // the spindle beside the tool.
    let mch = std::fs::read_to_string(tree_mch()).expect("the fixture reads");
    let y = r#", "travel": { "min": -200.0, "max": 200.0 }"#;
    assert_eq!(mch.matches(y).count(), 1, "the Y travel of the fixture");
    for (name, bare) in [("pose-no-y-travel", y), ("pose-no-x-travel", r#", "travel": { "min": -300.0, "max": 300.0 }"#)] {
        let file = tmp(&format!("{name}.mch"), &mch.replace(bare, ""));
        let rig = seed(&args_with(&format!("{name}.nc"), &file, &["--wcs", "G54=0,0,50"])).expect("seeds").machine.expect("a machine");
        assert!(rig.name().ends_with(".mch") && rig.source() == camcraft_sim::machine_model::BodySource::Generated, "{name}");
        for tip in [Point3::new(25.0, -15.0, 40.0), Point3::new(-30.0, 12.0, -2.0)] {
            let edges = rig.edges_at(tip).expect("poses");
            assert!(near(nose(&edges), tip), "{name}: the nose at {:?}, the tip at {tip:?}", nose(&edges));
        }
    }
}

#[test]
fn the_machine_is_posed_once_while_the_playhead_stands_still() {
    // Each frame of the window asks for the machine. While only the eye
    // moves, the playhead is the same, and to pose again would be wasted.
    let playback = Playback::new(seed(&args_with("pose-once.nc", &tree_mch(), &["--wcs", "G54=0,0,50"])).expect("seeds"));
    let first = playback.machine_at(3, 0.25).expect("poses");
    for _ in 0..5 {
        assert_eq!(playback.machine_at(3, 0.25).expect("poses"), first, "the same edges at the same playhead");
    }
    assert_eq!(playback.machine_poses(), 1, "one pose for six frames at one playhead");
    assert_ne!(playback.machine_at(3, 0.75).expect("poses"), first, "another place on the move");
    assert_ne!(playback.machine_at(4, 0.25).expect("poses"), first, "another move");
    assert_eq!(playback.machine_poses(), 3);
    // A refused machine is remembered too, and the stock is still played.
    let none = Playback::new(seed(&args_with("pose-once-none.nc", &tree_mch(), &[])).expect("seeds"));
    for _ in 0..3 {
        assert!(none.machine_at(0, 0.0).is_err());
    }
    assert_eq!(none.machine_poses(), 1);
}

#[test]
fn an_edge_that_passes_the_eye_is_cut_and_not_dropped() {
    // "Fit view" fits the stock, so a long edge of the machine often has one
    // end behind the eye. Dropped, the machine would lose lines as the eye
    // turns; cut, the line ends in front of the eye.
    use camcraft_simview::playback::Camera;
    let camera = Camera::fit(Point3::new(-50.0, -50.0, -50.0), Point3::new(50.0, 50.0, 50.0), 4.0 / 3.0);
    let eye = camera.preview().expect("the eye looks at the stock");
    let before = |d: f64| Point3::new(eye.eye.x + eye.fwd.x * d, eye.eye.y + eye.fwd.y * d, eye.eye.z + eye.fwd.z * d);
    let (w, h) = (640.0, 480.0);
    // A line in space with both ends off the axis of the eye, so that it
    // crosses the picture: from one side and behind the eye to the other.
    let point = |d: f64, r: f64, u: f64| {
        Point3::new(eye.eye.x + eye.fwd.x * d + eye.right.x * r + eye.up.x * u, eye.eye.y + eye.fwd.y * d + eye.right.y * r + eye.up.y * u, eye.eye.z + eye.fwd.z * d + eye.right.z * r + eye.up.z * u)
    };
    let (near_end, far_end) = (point(50.0, -20.0, 10.0), point(200.0, 80.0, -40.0));
    let whole = camera.project(far_end, w, h).expect("in front");
    let both = camera.project_line([near_end, far_end], w, h).expect("both ends are in front");
    assert_eq!(both, [camera.project(near_end, w, h).expect("in front"), whole], "a line in front is drawn as it is");
    // The same line, started behind the eye.
    let behind = point(-100.0, 40.0, -20.0);
    assert!(camera.project(behind, w, h).is_none(), "the start is behind the eye");
    let cut = camera.project_line([behind, far_end], w, h).expect("one end is behind: the line is cut, not dropped");
    assert_eq!(cut[1], whole, "the end in front is where it was");
    let len = |a: (f64, f64), b: (f64, f64)| ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
    assert!(len(cut[0], cut[1]) > len(both[0], both[1]) + 1.0, "the cut line is longer than the part between the two points in front: {cut:?} {both:?}");
    assert!(camera.project_line([before(-200.0), before(-100.0)], w, h).is_none(), "a line all behind the eye is not drawn");
}
