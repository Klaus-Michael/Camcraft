//! #536 (part of #290): a constant wire taper, end to end. A tapered
//! punch generates poses (D2), passes the wire laws through the whole
//! height and posts a golden through the generic wire post on the
//! synthetic fixture (taper codes and guide planes invented, D10); a
//! zero taper is the vertical golden byte for byte; an angle past the
//! machine's maximum and a U/V offset past its stroke or guides are
//! refused by name; a taper whose lower edge burns the part blocks the
//! post. Not exercised on a real EDM control (D10).
//!
//! Gate map (#536): covers motion::wire_edm (taper), sim::verify::wire
//! (the leaning kerf), app::operation::wire_op (the taper's door),
//! app::machine::wire_edm (lean, guides, U/V), app::posting_wire
//! (WireU, WireV) and the wire-iso.cps taper words.
//! Provenance: our own tests over our own synthetic fixture.

use flecs_ecs::prelude::World;

use camcraft_app::commands::{CreateOperation, EditOperationParams, GenerateOperation, History, ImportModel, LoadMachine};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::machine::parse_mch;
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef, WireContourOp, WireSide};
use camcraft_app::posting;
use camcraft_app::world::new_world;

const FIXTURE: &str = include_str!("edm/wire-iso-fixture.mch");
const WIRE: &str = "Generic ISO Wire EDM";
const VERTICAL: &str = "tests/golden/nc/wire-iso/wire_slug_punch.nc";
const NC: &str = "tests/golden/nc/wire-iso/wire_taper_punch.nc";
const CL: &str = "tests/golden/wire_taper_punch.cl";

fn cps() -> &'static str {
    camcraft_app::posting::builtin_post_text(WIRE).expect("registered")
}

/// A sharp 40 x 20 block from z = 0 to 12, centred on the origin.
fn block() -> Mesh {
    let pts = [(20.0, 10.0), (-20.0, 10.0), (-20.0, -10.0), (20.0, -10.0)];
    let p = |(x, y): (f64, f64), z: f64| Point3::new(x, y, z);
    let mut f = Vec::new();
    for i in 0..pts.len() {
        let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
        f.push(Triangle::new(Point3::new(0.0, 0.0, 12.0), p(a, 12.0), p(b, 12.0)));
        f.push(Triangle::new(Point3::new(0.0, 0.0, 0.0), p(b, 0.0), p(a, 0.0)));
        f.push(Triangle::new(p(a, 0.0), p(b, 0.0), p(b, 12.0)));
        f.push(Triangle::new(p(a, 0.0), p(b, 12.0), p(a, 12.0)));
    }
    Mesh::from_facets(f)
}

/// The machine `text` mounted and a punch around the block created at
/// `taper` degrees; the generator's answer returned.
fn punch(text: &str, taper: f64) -> (World, Result<(), String>) {
    punch_with(text, taper, None, 0.0)
}

/// [`punch`] with a no-core burnout (#540) and a closing overlap
/// (#3216) stated.
fn punch_with(text: &str, taper: f64, burnout: Option<f64>, overlap: f64) -> (World, Result<(), String>) {
    let world = new_world();
    let mut h = History::default();
    let m = parse_mch(text).expect("the fixture parses");
    h.execute(&world, LoadMachine::new(&world, "wire-iso.mch".into(), Some(m)).expect("mount"));
    h.execute(
        &world,
        camcraft_app::commands::AddTool::new(&world, "EDM-W025", camcraft_app::wire_tools::wire_tool(0.25))
            .expect("wire"),
    );
    h.execute(&world, ImportModel::from_mesh("block", block()));
    let op = WireContourOp {
        overlap,
        lead_arc_radius: None,
        compensation: Default::default(),
        top_z: Height::fixed(12.0),
        bottom_z: Height::fixed(0.0),
        condition: "C110".into(),
        side: WireSide::Punch,
        picks: camcraft_app::path_picks::PathPicks { start: vec![camcraft_app::path_picks::PathPick::xy(camcraft_app::geo2d::Point2::new(-30.0, 0.0))], exit: Vec::new(), tabs: Vec::new() },
        tabs: None,
        // The punch drops into a stated capture (#539's hold law).
        capture: true,
        both_pieces_restrained: false,
        stock_centered_in_xy_travel: false,
        taper_deg: taper,
        four_axis: None,
        burnout,
        clearance: camcraft_app::operation::DEFAULT_CLEARANCE,
        skims: Vec::new(),
        sharp_corners: false,
    };
    // #1800: the taper door refuses at the command, so its words come back as `made`.
    let c = match CreateOperation::new(&world, "Punch1", "EDM-W025", SrcRef::Entity("block".into()), OpParams::WireContour(op)) {
        Ok(c) => c,
        Err(e) => return (world, Err(e.to_string())),
    };
    h.execute(&world, c);
    let made = GenerateOperation::new(&world, "Punch1").map(|g| h.execute(&world, g)).map_err(|e| e.to_string());
    (world, made)
}

fn post(world: &World, tag: &str) -> Result<String, String> {
    let out = std::env::temp_dir().join(format!("camcraft-wire-taper-{tag}-{}.nc", std::process::id()));
    let posted = posting::post_script(world, &out, cps());
    let wrote = out.exists();
    let _ = std::fs::remove_file(&out);
    assert_eq!(wrote, posted.is_ok(), "{tag}: NC text is written only for a posted program");
    posted.map(|p| p.program)
}

fn golden(file: &str, text: &str) {
    if std::env::var_os("WRITE_GOLDEN").is_some() {
        std::fs::write(file, text).expect("write golden");
    }
    assert_eq!(text, std::fs::read_to_string(file).expect("golden present"), "{file} drifted");
}

/// Done means: a tapered punch posts and verifies; the CL golden shows
/// the poses and the NC golden the taper words from `edm.codes`.
#[test]
fn a_tapered_punch_posts_its_golden_and_its_cl_shows_the_poses() {
    let (world, made) = punch(FIXTURE, 3.0);
    made.expect("a 3 degree punch generates");
    let e = model::find_by_name(&world, "Punch1").expect("op");
    let path = model::toolpath_of(&world, &e).expect("generated").path;
    // Every side leans 3 degrees outward-down; the corners lean along
    // their mitre; the wire stands upright at the start hole.
    let lean = |a: [f64; 3]| a[0].hypot(a[1]).atan2(a[2]).to_degrees();
    let poses: Vec<[f64; 3]> = path.moves.iter().map(|m| m.axis.expect("every tapered move states its pose")).collect();
    assert!(poses.iter().all(|a| lean(*a) <= 15.0), "{poses:?}");
    assert!(poses.last().is_some_and(|a| lean(*a) == 0.0), "upright at the start hole");
    assert!(poses.iter().any(|a| (lean(*a) - 3.0).abs() < 1e-9), "a side point leans exactly the taper");
    let clause = posting::wire_clause(&world);
    assert!(clause.problems.is_empty(), "{:?}", clause.problems);
    golden(CL, &camcraft_app::cl::text::to_text(&path).expect("cl text"));
    let text = post(&world, "ok").expect("the tapered punch posts");
    golden(NC, &text);
    let lines: Vec<&str> = text.lines().collect();
    let at = |w: &str| lines.iter().position(|l| *l == w).unwrap_or_else(|| panic!("no {w} in\n{text}"));
    let (comp, on, off, cut) = (at("FX-COMP-OFF"), at("FX-TAPER-ON"), at("FX-TAPER-OFF"), at("FX-CUT"));
    assert!(comp < on && on < off && off < cut, "{text}");
    let moves = &lines[on + 1..off];
    assert!(moves.iter().all(|l| l.starts_with("G1 X") && l.contains(" U") && l.contains(" V")), "{text}");
    assert!(moves.last().is_some_and(|l| l.ends_with("U0. V0.")), "the lead-out stands the wire upright: {text}");
}

/// Done means: a zero taper is the vertical cut's golden byte for byte,
/// on the same fixture that now states the taper's codes and guides.
#[test]
fn a_zero_taper_is_the_vertical_golden_byte_for_byte() {
    let (world, made) = punch(FIXTURE, 0.0);
    made.expect("generates");
    let text = post(&world, "zero").expect("posts");
    assert_eq!(text, std::fs::read_to_string(VERTICAL).expect("golden present"));
}

/// Done means: a 30 degree request on a 15 degree machine is refused by
/// name, and a machine stating no maximum refuses any taper - at the
/// command door since #1800, before any generate.
#[test]
fn a_taper_past_the_machines_maximum_is_refused_by_name() {
    let (_, made) = punch(FIXTURE, 30.0);
    let err = made.expect_err("30 degrees on a 15 degree machine");
    assert!(err.contains("30.000 degree taper") && err.contains("at most 15.000 degrees"), "{err}");
    let (_, made) = punch(&FIXTURE.replace("\"max_taper_deg\": 15.0,", ""), 3.0);
    let err = made.expect_err("no stated maximum");
    assert!(err.contains("states no edm.max_taper_deg"), "{err}");
}

/// Done means: a U/V offset outside the stroke, a machine with no U
/// axis, and a plane outside the guides' reach each block the post by
/// name. (No guide planes at all is refused earlier, at the command
/// door: `a_taper_the_machine_cannot_post_is_refused_at_the_command_door`.)
#[test]
fn a_uv_offset_past_the_stroke_or_the_guides_is_refused_by_name() {
    let cases = [
        (FIXTURE.replace("\"min\": -5.0, \"max\": 5.0", "\"min\": -0.5, \"max\": 0.5"), "outside the U stroke -0.500..0.500"),
        (FIXTURE.replace("\"lower_guide_z\": -5.0,", "\"lower_guide_z\": 1.0,"), "outside the guides' reach"),
        (FIXTURE.replace("\"name\": \"U\"", "\"name\": \"W\""), "states no U axis"),
    ];
    for (i, (text, want)) in cases.iter().enumerate() {
        let (world, made) = punch(text, 3.0);
        made.expect("the cut itself generates");
        let err = post(&world, &format!("uv{i}")).expect_err(want);
        assert!(err.contains("Punch1") && err.contains(want), "{want}: {err}");
    }
}

/// The base of this tapered cut fits between the guides. Its top must fit too.
#[test]
fn work_above_the_upper_guide_blocks_the_post() {
    let short = FIXTURE.replace("\"upper_guide_z\": 25.0", "\"upper_guide_z\": 5.0");
    let (world, made) = punch(&short, 3.0);
    made.expect("the tapered punch generates");
    let err = post(&world, "upper-guide").expect_err("the upper guide is inside the work");
    assert!(err.contains("Punch1: work top Z12.000 is above the upper guide Z5.000"), "{err}");
}

/// #2923: the bottom of the work must fit above the lower guide too. A
/// vertical cut, so no U/V law can refuse first: the words are the span's own.
#[test]
fn work_below_the_lower_guide_blocks_the_post() {
    let high = FIXTURE.replace("\"lower_guide_z\": -5.0", "\"lower_guide_z\": 1.0");
    let (world, made) = punch(&high, 0.0);
    made.expect("the vertical punch generates");
    // `post` asserts that no NC file is written for a refused program.
    let err = post(&world, "lower-guide").expect_err("the lower guide is inside the work");
    assert!(err.contains("Punch1: work bottom Z0.000 is below the lower guide Z1.000, outside the guides' reach"), "{err}");
}

#[test]
fn guide_limits_use_the_setup_origin_and_include_stock_above_the_part() {
    use camcraft_app::commands::{SetStock, SetWcsOrigin};
    use camcraft_app::schema::Location;
    use camcraft_app::stock::StockShape;

    let guides = FIXTURE
        .replace("\"lower_guide_z\": -5.0", "\"lower_guide_z\": -9.7")
        .replace("\"upper_guide_z\": 25.0", "\"upper_guide_z\": 2.3");
    let (world, made) = punch(&guides, 0.0);
    made.expect("the vertical punch generates");
    let mut history = History::default();
    let origin = Location { pos: Point3::new(0.0, 0.0, 9.7), ..Location::default() };
    history.execute(&world, SetWcsOrigin::new(&world, origin).expect("set the work origin"));
    let mut post_stock = |stock_height, tag| {
        let shape = StockShape::Box { dx: 80.0, dy: 50.0, dz: stock_height };
        history.execute(&world, SetStock::new(&world, shape, Location::default()).expect("stock"));
        history.execute(&world, GenerateOperation::new(&world, "Punch1").expect("regenerate"));
        post(&world, tag)
    };
    // Both guides meet a face of the 12 mm work. In world Z the upper guide is 9.7 + 2.3.
    post_stock(12.0, "guide-at-stock").expect("the work fits up to the stated upper guide");
    let err = post_stock(12.001, "guide-in-stock").expect_err("the stock extends beyond the upper guide");
    assert!(err.contains("Punch1: work top Z2.301 is above the upper guide Z2.300"), "{err}");
}

/// Done means: a taper whose lower edge burns into the part blocks the
/// post - the wire laws read the leaning kerf at every height.
#[test]
fn a_taper_whose_lower_edge_gouges_the_part_blocks_the_post() {
    // Narrowing downward: at the bottom the wire stands 12 * tan 3 deg
    // inside the block's vertical wall.
    let (world, made) = punch(FIXTURE, -3.0);
    made.expect("the generator reads the profile on the top plane only");
    let err = post(&world, "gouge").expect_err("a gouging taper never posts");
    assert!(err.starts_with("post blocked") && err.contains("Punch1: wire gouge"), "{err}");
}

/// #536 x #540: the burnout's rings are cut vertical, so a taper asked
/// with a burnout is refused by name - never cut upright silently.
#[test]
fn a_taper_with_a_no_core_burnout_is_refused_by_name() {
    let (_, made) = punch_with(FIXTURE, 3.0, Some(0.5), 0.0);
    let err = made.expect_err("a tapered burnout");
    assert!(err.contains("Punch1") && err.contains("3.000 degree taper is asked with a no-core burnout"), "{err}");
    let (_, made) = punch_with(FIXTURE, 0.0, Some(0.5), 0.0);
    assert!(made.as_ref().map_or_else(|e| !e.contains("taper"), |()| true), "a vertical burnout is not refused for a taper: {made:?}");
}

/// #3216: a closing overlap beside a constant taper is refused by name
/// at the command door - the tapered cut leans one clean ring, and a
/// seam-overlapped lap is not one. A 3 degree taper at overlap 1 mm
/// once failed inside generation with "the wire path repeats a
/// point"; the door now names the pair, and the same overlap on the
/// vertical cut still rides its seam.
#[test]
fn a_closing_overlap_beside_a_taper_is_refused_by_name() {
    let (_, made) = punch_with(FIXTURE, 3.0, None, 1.0);
    let err = made.expect_err("a taper with a closing overlap");
    assert!(
        err.contains("a closing overlap is stated with a 3.000 degree taper") && err.contains("set the overlap to 0 or the taper to 0"),
        "{err}"
    );
    assert!(!err.contains("repeats a point"), "the refusal names the pair at the door, never the taper builder's own: {err}");
    let (world, made) = punch_with(FIXTURE, 0.0, None, 1.0);
    made.expect("a vertical overlap rides its seam");
    let e = model::find_by_name(&world, "Punch1").expect("op");
    let path = model::toolpath_of(&world, &e).expect("the overlapped path").path;
    assert!(path.notes.iter().any(|n| n.contains("rides 1.000 mm past its seam")), "{:?}", path.notes);
}

/// #1800 Done means: a non-zero taper on a machine that cannot post it is
/// refused by the operation's create AND edit commands (the doors the GUI
/// page and MCP's `edit_operation` both pass), in the words of
/// `app::machine::wire_edm::taper_door`; nothing is generated or posted
/// first. The same op at 0 degrees is admitted, and an angle-word machine
/// (no U/V moves) needs no guide planes.
#[test]
fn a_taper_the_machine_cannot_post_is_refused_at_the_command_door() {
    let no_guides = FIXTURE.replace("\"upper_guide_z\": 25.0,", "");
    let cases = [
        (FIXTURE.replace("\"max_taper_deg\": 15.0,", ""), "3.000 degree taper is asked, and machine SYNTHETIC WIRE EDM (FICTIONAL CODES) states no edm.max_taper_deg"),
        (FIXTURE.replace("\"max_taper_deg\": 15.0,", "\"max_taper_deg\": 2.0,"), "leans the wire at most 2.000 degrees"),
        (no_guides.clone(), "3.000 degree taper is asked, and machine SYNTHETIC WIRE EDM (FICTIONAL CODES) states no edm.lower_guide_z and edm.upper_guide_z"),
    ];
    for (text, want) in &cases {
        // Create: refused by name, no op enters the document.
        let (world, made) = punch(text, 3.0);
        let err = made.expect_err(want);
        assert!(err.contains(want), "{want}: {err}");
        assert!(model::find_by_name(&world, "Punch1").is_none(), "{want}: a refused op never enters the document");
        // Edit: the vertical op is admitted, its taper edit is refused.
        let (world, made) = punch(text, 0.0);
        made.expect("a vertical cut needs no taper limits");
        let e = model::find_by_name(&world, "Punch1").expect("op");
        let Some(OpParams::WireContour(mut w)) = model::operation_of(&world, &e).map(|o| o.params) else { panic!("a wire op") };
        w.taper_deg = -3.0;
        let err = EditOperationParams::new(&world, "Punch1", OpParams::WireContour(w)).map(|_| ()).expect_err(want).to_string();
        assert!(err.contains(want), "{want}: {err}");
    }
    // An angle-word machine states its lean as a word, not by guide
    // positions: no guide planes is admitted there.
    let angle = no_guides
        .replace("\"uv\": \"U{u} V{v}\"", "\"taper_angle\": \"FX-ANGLE A{angle}\"")
        .replace("\"max_taper_deg\": 15.0,", "\"max_taper_deg\": 15.0,\n    \"taper_angle\": { \"positive\": \"top_left\", \"corner\": \"mitre\" },");
    let (world, _) = punch(&angle, 3.0);
    assert!(model::find_by_name(&world, "Punch1").is_some(), "an angle-word machine needs no guide planes for a taper");
}

/// #4039: the origin at the part bottom, and the machine's lower guide
/// at Z0. The work bottom meets the guide, so a vertical and a tapered
/// cut post. A round-off of the origin (1e-12, or 0.1 + 0.2 - 0.3) is
/// no gap. A real gap is still refused by name, and its message never
/// reads "-0.000".
#[test]
fn a_work_bottom_at_the_lower_guide_is_within_reach() {
    use camcraft_app::commands::SetWcsOrigin;
    use camcraft_app::schema::Location;

    let at_zero = FIXTURE.replace("\"lower_guide_z\": -5.0", "\"lower_guide_z\": 0.0");
    let posted = |taper: f64, origin_z: f64, tag: &str| {
        let (world, made) = punch(&at_zero, taper);
        made.expect("the punch generates");
        let origin = Location { pos: Point3::new(0.0, 0.0, origin_z), ..Location::default() };
        History::default().execute(&world, SetWcsOrigin::new(&world, origin).expect("set the work origin"));
        post(&world, tag)
    };
    for taper in [0.0, 3.0] {
        for (i, z) in [0.0, 1e-12, 0.1 + 0.2 - 0.3].into_iter().enumerate() {
            if let Err(e) = posted(taper, z, &format!("bottom-at-guide-{taper}-{i}")) {
                panic!("taper {taper}, origin Z{z:e}: the work bottom meets the lower guide: {e}");
            }
        }
    }
    let err = posted(0.0, 0.01, "bottom-gap").expect_err("the work is 0.01 mm below the lower guide");
    assert!(err.contains("Punch1: work bottom Z-0.010 is below the lower guide Z0.000, outside the guides' reach"), "{err}");
    let err = posted(0.0, 1e-4, "bottom-small-gap").expect_err("the work is 0.0001 mm below the lower guide");
    assert!(err.contains("Punch1: work bottom Z-0.000100 is below the lower guide Z0.000"), "{err}");
    let err = posted(3.0, 0.01, "taper-gap").expect_err("the tapered work is below the lower guide");
    assert!(err.contains("Punch1") && err.contains("outside the guides' reach") && !err.contains("-0.000 "), "{err}");
}

/// #4039, the mirror: the work top at the upper guide is within reach,
/// with the origin's round-off; a real gap above it is refused.
#[test]
fn a_work_top_at_the_upper_guide_is_within_reach() {
    use camcraft_app::commands::SetWcsOrigin;
    use camcraft_app::schema::Location;

    let at_top = FIXTURE.replace("\"upper_guide_z\": 25.0", "\"upper_guide_z\": 12.0");
    let posted = |origin_z: f64, tag: &str| {
        let (world, made) = punch(&at_top, 0.0);
        made.expect("the punch generates");
        let origin = Location { pos: Point3::new(0.0, 0.0, origin_z), ..Location::default() };
        History::default().execute(&world, SetWcsOrigin::new(&world, origin).expect("set the work origin"));
        post(&world, tag)
    };
    posted(-1e-12, "top-at-guide").expect("the work top meets the upper guide");
    let err = posted(-0.01, "top-gap").expect_err("the work is 0.01 mm above the upper guide");
    assert!(err.contains("Punch1: work top Z12.010 is above the upper guide Z12.000, outside the guides' reach"), "{err}");
}
