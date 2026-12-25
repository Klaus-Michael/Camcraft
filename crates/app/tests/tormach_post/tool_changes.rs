//! Tormach tool-change positioning and the first face-job approach.
//! Provenance: our own tests over our own post and machine file.
//! Gate map (M4.4): covers app::posting, post::post (tormach.cps), motion::face.

use super::{TORMACH_MCH, read, run_doc};

/// Between tools, Z goes straight up in machine coordinates before the
/// G30 that may move X, Y and Z together - PathPilot's own Z-first order -
/// and the same holds for the first tool of the program.
#[test]
fn every_tool_change_lifts_z_before_g30() {
    let cps = read("assets/posts/tormach.cps");
    let stream = "PARAM SpindleSpeed 2000\nPARAM ClearancePlane 10\nTOOL 1 T1\nSECTION\nRapid X 0 Y 0 Z 5000\nFeed X 1000 Y 0 Z -1000 F 500000\nENDSECTION\n\
                  PARAM SpindleSpeed 2000\nPARAM ClearancePlane 10\nTOOL 2 T2\nSECTION\nRapid X 0 Y 0 Z 5000\nFeed X 1000 Y 0 Z -1000 F 500000\nENDSECTION\n";
    let out = run_doc(&cps, TORMACH_MCH, stream).expect("posts");
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let lines: Vec<&str> = out.program.lines().collect();
    let changes: Vec<usize> = (0..lines.len())
        .filter(|i| lines[*i].ends_with(" M6"))
        .collect();
    assert_eq!(changes.len(), 2, "two tool changes\n{}", out.program);
    for i in changes {
        assert_eq!(
            lines.get(i.saturating_sub(2)..i),
            Some(&["G53 G0 Z0", "G30"][..]),
            "Z up, then G30, before {}\n{}",
            lines[i],
            out.program
        );
    }
}

/// X and Y are unknown at the program's start and after every G30, so the
/// first move after a tool change is preceded by a G0 to its X Y alone:
/// PathPilot otherwise warns "Axis XY not specified by this or previous
/// motions" and the move starts wherever the table happens to be. #1614:
/// that traverse is made at the section's STATED clearance (a Z-only G0
/// first), never at whatever height the top of Z travel leaves the tip.
#[test]
fn the_first_move_after_a_tool_change_positions_xy_with_z_up() {
    let cps = read("assets/posts/tormach.cps");
    let stream = "PARAM SpindleSpeed 2000\nPARAM ClearancePlane 10\nTOOL 1 T1\nSECTION\nRapid X 25400 Y 12700 Z 5080\nFeed X 25400 Y 12700 Z -2540 F 254000\nENDSECTION\n\
                  PARAM SpindleSpeed 2000\nPARAM ClearancePlane 10\nTOOL 2 T2\nSECTION\nFeed X 50800 Y 0 Z -2540 F 254000\nENDSECTION\n";
    let out = run_doc(&cps, TORMACH_MCH, stream).expect("posts");
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let lines: Vec<&str> = out.program.lines().collect();
    let is_motion = |l: &&str| {
        ["G0 ", "G1 ", "G2 ", "G3 ", "G8"]
            .iter()
            .any(|g| l.starts_with(g))
            && !l.starts_with("G80")
    };
    let mut checked = 0;
    for (i, l) in lines.iter().enumerate() {
        if !l.ends_with(" M6") {
            continue;
        }
        let mut motions = lines[i..].iter().filter(|l| is_motion(l));
        let (first, second) = (motions.next(), motions.next());
        assert_eq!(first, Some(&"G0 Z0.3937"), "the stated clearance (10 mm) first\n{}", out.program);
        let second = second.unwrap_or_else(|| panic!("{}", out.program));
        assert!(
            second.starts_with("G0 X") && second.contains(" Y") && !second.contains('Z'),
            "then XY alone, not {second}\n{}",
            out.program
        );
        checked += 1;
    }
    assert_eq!(checked, 2, "{}", out.program);
    // The rapid's own target, then the rapid itself: Z comes straight down.
    assert!(
        out.program.contains("G0 X1 Y0.5\nG0 X1 Y0.5 Z0.2\n"),
        "{}",
        out.program
    );
    // A feed positions at the point the stream says it starts from (the
    // second tool's stream carries on from X1 Y0.5), then runs as planned.
    assert!(
        out.program.contains("G0 X1 Y0.5\nG1 X2 Y0 Z-0.1 F10\n"),
        "{}",
        out.program
    );
}

/// The machine's travel bands are in PROGRAM coordinates (relative to the
/// work offset, `assets/machines/AGENTS.md`), so the 770MX states its full
/// stroke each way: a band of -13.25..0 in Z blocked every clearance move
/// above G54 Z0 - the first real job through the GUI (a Face) refused to
/// post with "40 limit problem(s) ... the stroke is -336.550..0.000".
#[test]
fn a_face_job_on_the_built_in_770mx_passes_the_gate_and_posts_inch() {
    use camcraft_app::commands::{
        AddTool, CreateOperation, GenerateOperation, History, ImportModel, LoadMachine, SelectPost,
        SetStock,
    };
    use camcraft_app::geometry::{Point3, cube};
    use camcraft_app::operation::{Height, OpParams, SrcRef};
    use camcraft_app::schema::{Location, PostRef};
    use camcraft_app::stock::StockShape;
    use camcraft_app::tools::catalog;

    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(
        &world,
        LoadMachine::builtin(&world, "Tormach 770MX").expect("built-in machine"),
    );
    // #902: an inch program is an inch document's.
    h.execute(
        &world,
        camcraft_app::commands::SetUnits::new(&world, camcraft_app::units::Unit::Inches).expect("inch document"),
    );
    h.execute(
        &world,
        SelectPost::new(&world, PostRef::Named("Tormach PathPilot".into())).expect("post"),
    );
    let stock = SetStock::new(
        &world,
        StockShape::Box {
            dx: 60.0,
            dy: 60.0,
            dz: 20.0,
        },
        Location::default(),
    );
    h.execute(&world, stock.expect("stock"));
    h.execute(
        &world,
        ImportModel::from_mesh(
            "part",
            cube(Point3::new(0.0, 0.0, 0.0), Point3::new(40.0, 40.0, 19.0)),
        ),
    );
    // The catalog's 12000 rpm is over the 770MX's 10000 - a separate
    // gate refusal; this test is about travel, so run within the spindle.
    let mut tool = catalog()
        .into_iter()
        .find(|(n, _)| *n == "EM-0400-2FL")
        .map(|(_, t)| t)
        .expect("tool");
    tool.rpm = 8000.0;
    h.execute(
        &world,
        AddTool::new(&world, "EM-0400-2FL", tool).expect("add tool"),
    );
    // G54 is unplaced (the world origin, the stock's floor): clearance at
    // Z 25 mm and the cut at Z 19.5 both stand ABOVE G54 Z0.
    let face = OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        blend_turns: false, blend_radius: None,
        tilt: None,
        stepover: 3.0,
        clearance_z: Height::fixed(25.0),
        cut_z: Height::fixed(19.5),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    };
    h.execute(
        &world,
        CreateOperation::new(&world, "Face1", "EM-0400-2FL", SrcRef::Stock, face).expect("face"),
    );
    h.execute(
        &world,
        GenerateOperation::new(&world, "Face1").expect("generate"),
    );
    let path =
        std::env::temp_dir().join(format!("camcraft_tormach_face_{}.nc", std::process::id()));
    let posted = camcraft_app::posting::post_setup(&world, &path);
    let _ = std::fs::remove_file(&path);
    let posted =
        posted.unwrap_or_else(|e| panic!("the 770MX gate must pass a plain face job: {e}"));
    assert!(
        posted.program.contains("G20 G17 G90 G91.1 G94"),
        "{}",
        posted.program
    );
    // #131, found on the 770MX: the face's first move is a plunge FEED from
    // its clearance start, and after the tool change Z stands at the top of
    // travel - the program crawled the whole stroke at the plunge rate. The
    // post rapids to the start height (clearance, Z 25 mm = 0.9843 in) once
    // X Y are known, and the feed runs only the stretch the generator planned.
    let lines: Vec<&str> = posted.program.lines().collect();
    let first_feed = lines
        .iter()
        .position(|l| l.starts_with("G1 "))
        .expect("a feed");
    // Since #690 the face opens with its own approach rapid, so the line
    // before the feed restates X Y beside the clearance Z - still a rapid
    // down to clearance, never a feed from the top of travel. Since #6549 a
    // second rapid then goes on to the feed height (2 mm = 0.0787 in over
    // the stock top at Z 0.7874), and the feed runs only the last stretch.
    let stop = lines[first_feed - 1];
    assert!(
        stop.starts_with("G0 ") && stop.ends_with("Z0.8661"),
        "rapid to the feed height before the first feed\n{}",
        posted.program
    );
    let down = lines[first_feed - 2];
    assert!(
        down.starts_with("G0 ") && down.ends_with("Z0.9843"),
        "rapid to clearance before the feed height\n{}",
        posted.program
    );
    assert!(
        lines[first_feed - 3].starts_with("G0 X") && !lines[first_feed - 3].contains('Z'),
        "X Y first, Z up\n{}",
        posted.program
    );
}
