//! #2587: the 3D playback with no UI: the playhead, the eye, the line of a
//! finding, the refusal of a seed and the picture of the cut stock.
//!
//! Gate map: covers camcraft-simview src/playback.rs, src/playback and
//! src/viewer.rs.
//!
//! Provenance: our own fixtures.

use std::time::{Duration, Instant};

use camcraft_sim::geometry::Point3;
use camcraft_simview::check::judge;
use camcraft_simview::check::report::Report;
use camcraft_simview::play_seed::seed;
use camcraft_simview::playback::{Camera, Engine, Picture, Playback, SPEED, Transport};
use camcraft_simview::viewer::{load, Model};

use super::viewer::args;
use super::{program, tmp, TOOLS};

/// The slot program: moves on lines 8 to 12, then line 13 and 14 from `extra`.
pub fn loaded(name: &str, extra: &str) -> Model {
    load(&args(&tmp(name, &program(extra)), TOOLS)).expect("the inputs are good")
}

fn slot(name: &str) -> Playback {
    Playback::new(seed(&args(&tmp(name, &program("")), TOOLS)).expect("the slot program seeds"))
}

#[test]
fn the_playhead_steps_plays_and_stops_at_the_ends() {
    let mut t = Transport::new(vec![100.0, 50.0, 0.0, 200.0]);
    assert_eq!((t.at(), t.total(), t.playing()), (0, 4, false));
    t.step_back();
    assert_eq!(t.position(), 0.0);
    t.step_forward();
    assert_eq!(t.position(), 1.0);
    t.set_factor(1);
    t.advance(1.0);
    assert_eq!(t.position(), 1.0, "paused");
    t.play();
    t.advance(0.5 * 50.0 / SPEED);
    assert_eq!((t.at(), t.frac()), (1, 0.5));
    // A step back from inside a move goes to its start, then to the one before.
    t.step_back();
    assert_eq!((t.position(), t.playing()), (1.0, false));
    t.step_back();
    assert_eq!(t.position(), 0.0);
    // The path length sets the pace: 150 mm is two moves and the empty one.
    t.play();
    t.set_factor(4);
    t.advance(0.25 * 150.0 / SPEED);
    assert_eq!((t.position(), t.playing()), (3.0, true));
    t.advance(1e9);
    assert_eq!((t.position(), t.playing()), (4.0, false), "it stops at the end");
    t.step_forward();
    assert_eq!(t.position(), 4.0);
    t.play();
    assert_eq!((t.position(), t.playing()), (0.0, true), "play at the end starts again");
    t.advance(f64::NAN);
    assert_eq!(t.position(), 0.0);
}

#[test]
fn a_scrub_and_a_jump_pause_and_stay_in_range() {
    let mut t = Transport::new(vec![10.0; 3]);
    t.play();
    t.scrub(1.25);
    assert_eq!((t.at(), t.frac(), t.playing()), (1, 0.25, false));
    t.scrub(99.0);
    assert_eq!(t.position(), 3.0);
    t.scrub(-1.0);
    assert_eq!(t.position(), 0.0);
    t.scrub(f64::NAN);
    assert_eq!(t.position(), 0.0);
    t.seek(7);
    assert_eq!(t.position(), 3.0);
    let mut none = Transport::new(Vec::new());
    none.play();
    assert!(!none.playing());
}

#[test]
fn the_line_of_the_playhead_and_the_tool_follow_the_moves() {
    let mut p = slot("play-lines.nc");
    assert_eq!(p.lines(), [8, 9, 10, 11, 12]);
    for (at, line) in p.lines().to_vec().into_iter().enumerate() {
        p.seek_line(Some(line));
        assert_eq!((p.transport.at(), p.line(), p.note()), (at, Some(line), None));
    }
    p.transport.seek(5);
    assert_eq!(p.line(), None);
    // Half way along the slot of line 11, from X-30 to X30 at Z-2.
    let tool = p.tool_at(3, 0.5).expect("a tool");
    assert!(tool.tip.x.abs() < 1e-9 && (tool.tip.z + 2.0).abs() < 1e-9, "{:?}", tool.tip);
    assert!((tool.radius - 5.0).abs() < 1e-12 && !tool.ball);
    let end = p.tool_at(5, 0.0).expect("a tool at the end");
    assert!((end.tip.z - 10.0).abs() < 1e-9, "{:?}", end.tip);
    // The stock is 80 x 40 x 10 and keeps the cell of the check.
    assert_eq!(p.bounds(), (Point3::new(-40.0, -20.0, -10.0), Point3::new(40.0, 20.0, 0.0)));
    assert!((p.cell() - 0.625).abs() < 1e-9, "{}", p.cell());
}

#[test]
fn a_picture_that_lags_a_paused_playhead_says_so() {
    let mut p = slot("play-behind.nc");
    assert_eq!(p.behind(0), None);
    p.transport.seek(5);
    assert_eq!(p.behind(2), Some("Still cutting: this picture has 2 of 5 moves, not 5".to_owned()));
    assert_eq!(p.behind(5), None);
    p.transport.play();
    assert_eq!(p.behind(2), None, "a playing picture follows the playhead");
}

#[test]
fn a_large_stock_is_drawn_in_coarser_cells() {
    let mut a = args(&tmp("play-large.nc", &program("")), TOOLS);
    a.stock = [-100.0, -80.0, -20.0, 100.0, 80.0, 0.0];
    a.cell = Some(0.2);
    let p = Playback::new(seed(&a).expect("seeds"));
    let cells = 200.0 * 160.0 * 20.0 / p.cell().powi(3);
    assert!((cells - 1.0e6).abs() < 1.0, "{cells}");
}

/// The slot program on a stock of `x` by `y` by `z` mm, top at Z0.
pub fn stocked(name: &str, x: f64, y: f64, z: f64) -> Playback {
    let mut a = args(&tmp(name, &program("")), TOOLS);
    a.stock = [-x / 2.0, -y / 2.0, -z, x / 2.0, y / 2.0, 0.0];
    Playback::new(seed(&a).expect("seeds"))
}

#[test]
fn a_thin_sheet_is_drawn_in_cells_for_its_face() {
    // 1000 x 600 is the largest face of each, however the sheet stands.
    for (i, (x, y, z)) in [(1000.0, 600.0, 3.0), (600.0, 3.0, 1000.0), (3.0, 1000.0, 600.0)].into_iter().enumerate() {
        let p = stocked(&format!("play-sheet{i}.nc"), x, y, z);
        let cells = 1000.0 * 600.0 / p.cell().powi(2);
        assert!((cells - 7.0e4).abs() < 1.0, "{x} x {y} x {z}: {cells}");
    }
    // A block keeps the cell that its volume or the check gave it.
    let block = stocked("play-block.nc", 200.0, 160.0, 20.0);
    assert!((block.cell() - 0.64_f64.cbrt()).abs() < 1e-9, "{}", block.cell());
    let small = stocked("play-small.nc", 80.0, 40.0, 10.0);
    assert!((small.cell() - 0.625).abs() < 1e-9, "{}", small.cell());
}

#[test]
fn a_stock_at_most_a_cell_thick_is_known_in_each_direction() {
    for (i, (x, y, z)) in [(1000.0, 600.0, 0.5), (0.5, 600.0, 1000.0), (600.0, 0.5, 1000.0)].into_iter().enumerate() {
        assert!(stocked(&format!("play-foil{i}.nc"), x, y, z).at_most_a_cell_thick(), "{x} x {y} x {z}");
    }
    // The face limit leaves a cell under the smallest side.
    assert!(!stocked("play-2mm.nc", 1000.0, 600.0, 2.0).at_most_a_cell_thick());
    assert!(!stocked("play-thick.nc", 200.0, 160.0, 20.0).at_most_a_cell_thick());
}

/// A stock of `x` by `y` by `z` mm, evenly about Z0, so that both cell centres
/// can lie on its faces (#8543): its playback with the check's cell `check`.
fn about_zero(name: &str, [x, y, z]: [f64; 3], check: Option<f64>) -> Playback {
    let mut a = args(&tmp(name, &program("")), TOOLS);
    a.stock = [-x / 2.0, -y / 2.0, -z / 2.0, x / 2.0, y / 2.0, z / 2.0];
    a.cell = check;
    Playback::new(seed(&a).expect("seeds"))
}

#[test]
fn a_stock_as_thick_as_the_checks_cell_is_known() {
    let p = about_zero("play-as-check.nc", [200.0, 160.0, 2.0], Some(2.0));
    assert_eq!(p.cell(), 2.0);
    assert!(p.at_most_a_cell_thick());
}

#[test]
fn rounding_in_stock_thickness_still_reports_at_most_a_cell_thick() {
    for (name, zlo, zhi, cell) in [
        ("play-round-09.nc", 0.45_f64, 1.35_f64, 0.9_f64),
        ("play-round-18.nc", 0.9_f64, 2.7_f64, 1.8_f64),
    ] {
        let mut a = args(&tmp(name, &program("")), TOOLS);
        a.stock = [-40.0, -20.0, zlo, 40.0, 20.0, zhi];
        a.cell = Some(cell);
        let p = Playback::new(seed(&a).expect("seeds"));
        assert_eq!(p.cell(), cell, "{name}");
        assert!(p.at_most_a_cell_thick(), "{name}: hi-lo={} vs cell={}", zhi - zlo, p.cell());
    }
}

#[test]
fn a_stock_as_thick_as_the_volume_limits_cell_is_known() {
    let p = about_zero("play-as-volume.nc", [1000.0, 1000.0, 1.0], None);
    assert_eq!(p.cell(), 1.0);
    assert!(p.at_most_a_cell_thick());
}

#[test]
fn the_face_limit_makes_no_cell_larger_than_the_smallest_side() {
    for (i, (x, y, z)) in [(1000.0, 600.0, 2.0), (600.0, 2.0, 1000.0), (2.0, 1000.0, 600.0)].into_iter().enumerate() {
        let p = stocked(&format!("play-cap{i}.nc"), x, y, z);
        assert!((p.cell() - 1.998).abs() < 1e-9, "{x} x {y} x {z}: {}", p.cell());
    }
    // A sheet thinner than the check's cell keeps that cell, or the volume's.
    let mut a = args(&tmp("play-half.nc", &program("")), TOOLS);
    a.stock = [-500.0, -300.0, -0.5, 500.0, 300.0, 0.0];
    let seeded = seed(&a).expect("seeds");
    let finest = seeded.inputs.cell.max(0.3_f64.cbrt());
    assert_eq!(Playback::new(seeded).cell(), finest);
}

#[test]
fn a_sheet_at_the_cell_of_its_thickness_is_drawn() {
    // The sheet lies evenly about Z0, where the grid starts. The face alone
    // gives cells of 2.93 mm, with centres outside it, and cells of its full
    // 2.5 mm have their centres on its faces: both draw nothing.
    let mut a = args(&tmp("play-capped.nc", &program("")), TOOLS);
    a.stock = [-500.0, -300.0, -1.25, 500.0, 300.0, 1.25];
    let p = Playback::new(seed(&a).expect("seeds"));
    assert!((p.cell() - 2.4975).abs() < 1e-9 && !p.at_most_a_cell_thick(), "{}", p.cell());
    let (lo, hi) = p.bounds();
    let camera = Camera::fit(lo, hi, 160.0 / 120.0);
    let mut engine = Engine::spawn(&p).expect("threads");
    let seen = picture(&mut engine, 0, camera).shade.iter().filter(|s| **s > 0).count();
    assert!(seen > 2000, "{seen}");
}

#[test]
fn dropping_an_engine_does_not_wait_for_the_stock_to_be_built() {
    // Building this sheet takes seconds in a debug build, far over the bound,
    // and a drop that joins the worker waits for all of it.
    let sheet = stocked("play-drop.nc", 1000.0, 600.0, 3.0);
    let engine = Engine::spawn(&sheet).expect("threads");
    let from = Instant::now();
    drop(engine);
    let took = from.elapsed();
    assert!(took < Duration::from_secs(1), "{took:?}");
}

#[test]
fn a_finding_takes_the_playhead_to_its_line_and_pauses() {
    let mut model = loaded("play-finding.nc", "G0 Z10.\nG0 X350.\n");
    let p = model.playback_mut().expect("a playback");
    p.transport.play();
    let fail = model.findings().iter().position(|f| f.lines.as_ref().and_then(|l| l.first()) == Some(13)).expect("line 13");
    model.select_finding(fail);
    let p = model.playback_mut().expect("a playback");
    assert_eq!((p.line(), p.transport.playing(), p.note()), (Some(13), false, None));
    p.transport.seek(0);
    assert!(model.select_line(13).is_some());
    assert_eq!(model.playback_mut().expect("a playback").line(), Some(13));
}

#[test]
fn a_finding_on_a_line_with_no_move_leaves_the_playhead() {
    let a = args(&tmp("play-nomove.nc", &program("")), TOOLS);
    let mut r = Report::default();
    r.not_judged("stock", "line 5: the tool change");
    r.not_judged("machine limits", "no machine file");
    r.fail("stock", "line 9: the rapid");
    let mut model = Model::new(&program(""), &r);
    model.set_seed(seed(&a));
    let note = |model: &mut Model| {
        let p = model.playback_mut().expect("a playback");
        (p.line(), p.transport.at(), p.note().unwrap_or_default().to_owned())
    };
    model.select_finding(2);
    assert_eq!(note(&mut model), (Some(9), 1, String::new()));
    model.playback_mut().expect("a playback").transport.play();
    model.select_finding(0);
    assert!(!model.playback_mut().expect("a playback").transport.playing(), "a click on a finding pauses");
    assert_eq!(note(&mut model), (Some(9), 1, "Line 5 has no played move: the playhead did not move.".to_owned()));
    model.select_finding(1);
    assert_eq!(note(&mut model), (Some(9), 1, "This finding names no line of the program: the playhead did not move.".to_owned()));
}

#[test]
fn a_refused_seed_keeps_the_findings_and_the_result() {
    // G55 has no --wcs: the check judges the program, the seed cannot place it.
    let a = args(&tmp("play-refused.nc", &program("G55\nG0 X0. Y0. Z10.\n")), TOOLS);
    let model = load(&a).expect("the check runs");
    let why = seed(&a).expect_err("the seed refuses");
    assert_eq!(model.playback().expect("a seed was given").expect_err("refused"), why);
    let report = judge(&a).expect("judged");
    assert_eq!(model.exit_code(), report.exit_code());
    assert_eq!(model.findings(), report.findings());
}

#[test]
fn the_playback_does_not_change_the_exit_code_or_the_verdict() {
    let a = args(&tmp("play-same.nc", &program("G0 Z10.\nG0 X350.\n")), TOOLS);
    let report = judge(&a).expect("judged");
    let mut model = load(&a).expect("loaded");
    model.playback_mut().expect("a playback").transport.seek(99);
    assert_eq!((model.exit_code(), model.verdict()), (report.exit_code(), "result: FAILED"));
    assert!(model.playback().is_some_and(|p| p.is_ok()));
}

#[test]
fn the_camera_projects_and_fits_the_whole_stock() {
    let (lo, hi) = (Point3::new(-40.0, -20.0, -10.0), Point3::new(40.0, 20.0, 0.0));
    let centre = Point3::new(0.0, 0.0, -5.0);
    for (w, h) in [(640.0, 400.0), (300.0, 500.0)] {
        let mut camera = Camera::fit(lo, hi, w / h);
        let (x, y) = camera.project(centre, w, h).expect("in front");
        assert!((x - w / 2.0).abs() < 1e-6 && (y - h / 2.0).abs() < 1e-6, "{x} {y}");
        for i in 0..8 {
            let pick = |bit: u32, a: f64, b: f64| if i >> bit & 1 == 0 { a } else { b };
            let corner = Point3::new(pick(0, lo.x, hi.x), pick(1, lo.y, hi.y), pick(2, lo.z, hi.z));
            let (x, y) = camera.project(corner, w, h).expect("in front");
            assert!((0.0..=w).contains(&x) && (0.0..=h).contains(&y), "{w}x{h}: corner {i} at {x} {y}");
        }
        // Up in the world is up in the picture, and a pan carries the target.
        assert!(camera.project(Point3::new(0.0, 0.0, 10.0), w, h).expect("in front").1 < h / 2.0);
        camera.pan(30.0, 20.0, h);
        let (x, y) = camera.project(centre, w, h).expect("in front");
        assert!((x - w / 2.0 - 30.0).abs() < 1e-6 && (y - h / 2.0 - 20.0).abs() < 1e-6, "{x} {y}");
        let far = camera.distance;
        camera.zoom(2.0);
        assert!((camera.distance - far / 2.0).abs() < 1e-9);
        camera.zoom(0.0);
        camera.orbit(0.0, 9.0);
        assert!(camera.elevation < 1.6 && camera.preview().is_some());
    }
    let camera = Camera::fit(lo, hi, 1.0);
    let eye = camera.preview().expect("a camera").eye;
    let behind = Point3::new(2.0 * eye.x, 2.0 * eye.y, 2.0 * eye.z);
    assert_eq!(camera.project(behind, 100.0, 100.0), None);
}

/// Drive `engine` until the picture of move `at` is drawn and nothing is left.
fn picture(engine: &mut Engine, at: usize, camera: Camera) -> Picture {
    let end = Instant::now() + Duration::from_secs(120);
    loop {
        engine.drive(at, 0.0, camera, 160, 120).expect("the playback runs");
        if let Some(p) = engine.picture().filter(|p| p.at == at && !engine.busy()) {
            return p.clone();
        }
        assert!(Instant::now() < end, "no picture of move {at}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn the_picture_is_not_empty_and_changes_with_the_cut() {
    let p = slot("play-picture.nc");
    let (lo, hi) = p.bounds();
    let camera = Camera::fit(lo, hi, 160.0 / 120.0);
    let mut engine = Engine::spawn(&p).expect("threads");
    let uncut = picture(&mut engine, 0, camera);
    let cut = picture(&mut engine, 5, camera);
    for p in [&uncut, &cut] {
        assert_eq!((p.w, p.h, p.shade.len(), p.unresolved), (160, 120, 160 * 120, 0));
        let seen = p.shade.iter().filter(|s| **s > 0).count();
        assert!((2000..16_000).contains(&seen), "{seen}");
    }
    let changed = uncut.shade.iter().zip(&cut.shade).filter(|(a, b)| a != b).count();
    assert!(changed > 200, "{changed}");
    assert_eq!(picture(&mut engine, 0, camera).shade, uncut.shade, "back to the uncut stock");
}

#[test]
fn the_banded_picture_is_the_picture_of_one_march() {
    use camcraft_sim::play::FieldPlay;
    use camcraft_simview::playback::{trace, Shot};

    let p = slot("play-bands.nc");
    let (lo, hi) = p.bounds();
    let camera = Camera::fit(lo, hi, 4.0 / 3.0);
    let mut play = FieldPlay::from_seed(p.inputs().clone()).expect("builds");
    play.seek(5).expect("cuts");
    let view = std::sync::Arc::new(play.view());
    let whole = view.stock.preview(None, &camera.preview().expect("a camera"), 160, 121, view.tol).expect("marched");
    let banded = trace(&Shot { stock: view.clone(), camera, w: 160, h: 121, at: 5, frac: 0.0 }).expect("traced");
    let differ = whole.depth.iter().zip(&banded.shade).filter(|(d, s)| d.is_finite() != (**s > 0)).count();
    assert!(differ <= 4, "{differ}");
    let light = |i: usize| 1 + (whole.shade[i].clamp(0.0, 1.0) * 254.0) as i32;
    let off = (0..banded.shade.len()).filter(|&i| banded.shade[i] > 0 && (light(i) - i32::from(banded.shade[i])).abs() > 2).count();
    assert!(off <= 20, "{off}");
    let none = trace(&Shot { stock: view, camera, w: 0, h: 121, at: 5, frac: 0.0 });
    assert_eq!(none, Err("the picture has no pixel".to_owned()));
}

#[test]
fn the_tool_outline_has_its_radius_and_a_round_end_for_a_ball() {
    use camcraft_simview::playback::Tool;

    let camera = Camera::fit(Point3::new(-10.0, -10.0, -10.0), Point3::new(10.0, 10.0, 0.0), 1.0);
    let tip = Point3::new(1.0, 2.0, 3.0);
    for ball in [false, true] {
        let lines = Tool { tip, radius: 4.0, ball }.outline(&camera);
        let all: Vec<&Point3> = lines.iter().flatten().collect();
        let low = all.iter().map(|p| p.z).fold(f64::INFINITY, f64::min);
        assert!((low - tip.z).abs() < 1e-9, "ball {ball}: the lowest point is the tip, got {low}");
        let wide = all.iter().map(|p| (p.x - tip.x).hypot(p.y - tip.y)).fold(0.0, f64::max);
        assert!((wide - 4.0).abs() < 1e-9, "{wide}");
        // A flat end is a full circle at the tip; a ball has one point there.
        let at_tip = all.iter().filter(|p| (p.z - tip.z).abs() < 1e-9).count();
        assert_eq!(at_tip > 10, !ball, "ball {ball}: {at_tip}");
    }
}
