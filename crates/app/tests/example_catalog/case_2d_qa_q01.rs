// Provenance: clean-room checks of the catalog case 2d/qa-q01-plate (#3433),
// the QA part q01 of the release swarm (#2582), over CamCraft's own posted
// program. Pulled into example_catalog.rs with `include!` so each test keeps
// its name (the case contract test lists `catalog_2d_qa_q01_plate::regenerates`
// and `catalog_2d_qa_q01_plate::rebuilds`).

mod catalog_2d_qa_q01_plate {
    use super::*;
    #[test]
    fn regenerates() {
        run_case("2d", "qa-q01-plate", "regenerates", regenerate);
    }
    #[test]
    fn rebuilds() {
        run_case("2d", "qa-q01-plate", "rebuilds", rebuild);
    }
}

/// The distance of a block's XY word pair from a point; `None` without both.
fn q01_dist(block: &str, cx: f64, cy: f64) -> Option<f64> {
    Some((word(block, 'X')? - cx).hypot(word(block, 'Y')? - cy))
}

/// The cutting blocks (`G1`, `G2`, `G3`) of an operation of the q01 program.
fn q01_cuts<'a>(program: &'a str, op: &str) -> Vec<&'a str> {
    section(program, op)
        .into_iter()
        .filter(|l| matches!(l.split_whitespace().next(), Some("G1" | "G2" | "G3")))
        .collect()
}

/// #3433: the q01 plate posts what its README says, and each operation is
/// there for a reason that the program shows. The program is in the stock
/// frame: G54 is the stock top, front-left corner (so the plate is Z-1 to
/// Z-13 under a 1 mm skin and its centre is X63 Y43).
#[test]
fn q01_plate_case_posts_each_operation_for_its_reason() {
    let dir = repo("examples/catalog/2d/qa-q01-plate");
    let nc = fs::read_to_string(dir.join("qa-q01-plate.nc")).expect("read qa-q01-plate.nc");
    let script = fs::read_to_string(dir.join("build.camscript")).expect("read build.camscript");

    let kinds: Vec<&str> = nc
        .lines()
        .filter(|l| l.starts_with("(OPERATION: "))
        .filter_map(|l| l.split(" - ").nth(1))
        .collect();
    assert_eq!(
        kinds,
        ["FACE", "2D POCKET", "2D CONTOUR", "DRILL", "DRILL", "DRILL", "DRILL", "2D CHAMFER"],
        "face, pocket, contour, spot, peck, tap drill, tap, chamfer - in this order"
    );
    assert!(nc.lines().any(|l| l.starts_with("G21 ")), "the Tormach post states millimetres");
    // The contour keeps its default lead (#3019) and the spot keeps its
    // default depth into the 5 mm pilot (#3020): the script holds no workaround.
    assert!(!script.contains("lead"), "the Outside contour must use the default lead");
    assert!(!script.contains("lead: \"none\""), "no lead workaround (#3019)");

    // Face: one level, 1 mm off the 13 mm stock down to the part top.
    let face = q01_cuts(&nc, "Face");
    assert!(!face.is_empty() && face.iter().all(|l| word(l, 'Z') == Some(-1.0)), "the face cuts only at Z-1: {face:?}");

    // Pocket: two 3 mm levels to the 6 mm floor (Z-7), and the tool never
    // goes nearer to the island centre than island radius 8 + tool radius 3.
    let pocket = q01_cuts(&nc, "Pocket");
    let low = pocket.iter().filter_map(|l| word(l, 'Z')).fold(f64::INFINITY, f64::min);
    assert_eq!(low, -7.0, "the pocket floor is 6 mm below the part top (Z-1)");
    for l in pocket.iter().filter(|l| word(l, 'Z').is_some_and(|z| z < -1.0)) {
        let d = q01_dist(l, 63.0, 43.0).unwrap_or(f64::INFINITY);
        assert!(d >= 10.99, "the island stands: {l} is {d} mm from its centre (8 + 3 needed)");
    }
    // The only rapids below the part top are inside the pocket opening
    // (X33..93, Y23..63), over the level that is already cleared (Z-4).
    for l in nc.lines().filter(|l| l.starts_with("G0 ")) {
        if let Some(z) = word(l, 'Z').filter(|z| *z < -1.0) {
            let (x, y) = (word(l, 'X').unwrap_or(f64::NAN), word(l, 'Y').unwrap_or(f64::NAN));
            assert!((33.0..=93.0).contains(&x) && (23.0..=63.0).contains(&y) && z >= -4.0, "rapid through stock: {l}");
        }
    }

    // Contour: 3 mm levels through the 13 mm stock to its bottom (Z-13), the
    // level Z-12 is the tab top, and the tabs are ridden at Z-11.95.
    let outside = q01_cuts(&nc, "Outside");
    let mut levels: Vec<f64> = Vec::new();
    for z in outside.iter().filter_map(|l| word(l, 'Z')) {
        if !levels.contains(&z) {
            levels.push(z);
        }
    }
    levels.sort_by(|a, b| b.total_cmp(a));
    assert_eq!(levels, [-4.0, -7.0, -10.0, -11.95, -12.0, -13.0], "contour levels and the tab ride");
    let rides = outside.iter().filter(|l| word(l, 'Z') == Some(-11.95)).count();
    assert_eq!(rides, 6, "the Z-13 pass rides over the tabs just above the tab top Z-12: {rides} blocks");
    assert!(outside.iter().any(|l| l.starts_with("G2 ")), "the R6 corners are arcs");

    // Holes: spot all five, G83 on the four through holes, one tap drill,
    // one M6 tap with its feed the spindle speed times the 1 mm pitch.
    let spot = section(&nc, "Spot");
    assert_eq!(spot.iter().filter(|l| l.starts_with("G81 ")).count(), 5, "spot: five G81 dimples");
    assert!(spot.iter().any(|l| l.starts_with("G81 X63 Y43 Z-3 ")), "the pilot is spotted too (#3020)");
    let peck = section(&nc, "Peck drill");
    let g83: Vec<&&str> = peck.iter().filter(|l| l.starts_with("G83 ")).collect();
    assert_eq!(g83.len(), 4, "four through holes pecked: {peck:?}");
    assert!(g83.iter().all(|l| l.contains(" Q4 ") && word(l, 'Z') == Some(-15.983)), "Q4 to the point past the bottom: {g83:?}");
    assert!(section(&nc, "Tap drill").contains(&"G81 X63 Y43 Z-11 R0 F400"), "the 5 mm pilot, 10 mm deep from the island top");
    let tap = section(&nc, "Tap M6");
    assert!(tap.contains(&"S600 M3"), "tap spindle speed: {tap:?}");
    assert!(tap.contains(&"G84 X63 Y43 Z-9 R0 F600"), "G84 feed 600 = S600 x 1.0 mm pitch: {tap:?}");

    // Chamfer: one level, 0.5 mm below the part top, around the plate edge.
    let chamfer = q01_cuts(&nc, "Chamfer");
    assert!(!chamfer.is_empty() && chamfer.iter().all(|l| word(l, 'Z') == Some(-1.5)), "chamfer at Z-1.5: {chamfer:?}");
    assert!(chamfer.iter().all(|l| word(l, 'X').is_some_and(|x| (3.0..=123.0).contains(&x))), "the chamfer stays on the plate outline");
}
