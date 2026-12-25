//! #2586: `camcraft-sim check` exits 2 when a check fails, and each
//! finding names its NC line: a travel past a stated stroke (#2585, in
//! program coordinates), a
//! machine-part collision on the generated model (#2584), and a rapid
//! through material in the simulated stock.
//!
//! Gate map: covers camcraft-simview src/check.
//!
//! Provenance: our own fixtures; `vmc-tree.mch` and `vmc-stroke.mch` are
//! our own machine files.

use super::{at, check, program, text, tmp, tree_mch, STOCK, TOOLS};

fn run(name: &str, extra: &str, stock: &str) -> (Option<i32>, String) {
    let nc = tmp(name, &program(extra));
    let (post, mch) = (at("assets/posts/fanuc.cps"), tree_mch());
    let o = check(&[&nc, "--post", &post, "--machine", &mch, "--stock", stock, "--tools", TOOLS, "--wcs", "G54=0,0,50"]);
    (o.status.code(), text(&o))
}

#[test]
fn check_names_the_line_of_a_travel_past_the_stroke() {
    // Line 12 lifts, line 13 rapids to X350: the X stroke is -300..300.
    let (code, out) = run("travel.nc", "G0 Z10.\nG0 X350.\n", STOCK);
    assert_eq!(code, Some(2), "{out}");
    assert!(
        out.contains("FAIL        machine limits: line 13: the move reaches 350.000 in X, the stroke is -300.000..300.000"),
        "{out}"
    );
    assert_eq!(out.lines().filter(|l| l.starts_with("FAIL ")).count(), 1, "only the travel fails:\n{out}");
    assert!(out.ends_with("result: FAILED\n"), "{out}");
}

#[test]
fn check_fails_a_program_that_spans_more_than_the_slide() {
    // #5817: `vmc-stroke.mch` is `vmc-tree.mch` with a 100 mm X slide. The
    // cut reaches X-30 and line 13 rapids to X80: each move is inside the
    // -300..300 travel, together they span 110 mm.
    let mch = at("crates/simview/tests/fixtures/vmc-stroke.mch");
    let run = |name: &str, extra: &str| {
        let nc = tmp(name, &program(extra));
        let post = at("assets/posts/fanuc.cps");
        let o = check(&[&nc, "--post", &post, "--machine", &mch, "--stock", STOCK, "--tools", TOOLS, "--wcs", "G54=0,0,50"]);
        (o.status.code(), text(&o))
    };
    let (code, out) = run("span-long.nc", "G0 Z10.\nG0 X80.\n");
    assert_eq!(code, Some(2), "{out}");
    assert!(out.contains("FAIL        machine limits: line "), "{out}");
    assert!(out.contains(": the program spans 110.000 mm in X, the slide is 100.000 mm long"), "{out}");
    assert!(!out.contains("the move reaches"), "no move leaves the travel:\n{out}");
    // To X60 the program spans 90 mm: it fits the slide.
    let (_, out) = run("span-fits.nc", "G0 Z10.\nG0 X60.\n");
    assert!(!out.contains("FAIL        machine limits"), "{out}");
    assert!(out.contains("PASS        machine limits: "), "{out}");
}

#[test]
fn check_names_the_line_of_a_machine_part_collision() {
    // Line 12 feeds down to work Z-60: machine Z-10 with G54 at Z50, so
    // the spindle body (nose at machine Z0 is the table top) enters
    // the Y slide.
    let (code, out) = run("crash.nc", "G1 Z-60. F300.\n", "-40,-20,-80,40,20,0");
    assert_eq!(code, Some(2), "{out}");
    assert!(
        out.contains("FAIL        machine model: line 12: the spindle body of part head meets part y at machine X30.000 Y0.000 Z-"),
        "{out}"
    );
    assert!(out.contains("(judged on a generated model)"), "{out}");
    assert!(!out.contains("machine model: line 11"), "the cut at Z-2 is clear:\n{out}");
    // 60 mm deep with a 20 mm flute: the holder (40 mm) enters the stock.
    assert!(out.contains("FAIL        holder law: line 12: the holder of T1 meets material at X30.000 Y0.000 Z-"), "{out}");
}

#[test]
fn check_names_the_line_of_a_fixture_hit() {
    // The slot (line 11) ends at X30 with a 10 mm tool: its edge reaches
    // X35, into a clamp box that stands from X34.
    let nc = tmp("fixture.nc", &program(""));
    let (post, mch) = (at("assets/posts/fanuc.cps"), tree_mch());
    let o = check(&[
        &nc, "--post", &post, "--machine", &mch, "--stock", STOCK, "--tools", TOOLS, "--wcs", "G54=0,0,50", "--fixture",
        "34,-5,-10,40,5,5",
    ]);
    let out = text(&o);
    assert_eq!(o.status.code(), Some(2), "{out}");
    assert!(out.contains("FAIL        fixture law: line 11: the "), "{out}");
    assert!(out.contains("of T1 strikes a fixture box"), "{out}");
}

#[test]
fn check_names_the_line_of_a_rapid_through_material() {
    // Line 12 rapids down from the slot floor (Z-2) into uncut stock.
    let (code, out) = run("rapid.nc", "G0 Z-3.\n", STOCK);
    assert_eq!(code, Some(2), "{out}");
    assert!(out.contains("FAIL        stock: line 12: the rapid runs T1 through material at X30.000 Y0.000 Z-"), "{out}");
    assert!(!out.contains("stock: line 9"), "the rapid to Z2 is in air:\n{out}");
}

fn rib_program(name: &str, crossing: &str) -> String {
    // The two slots leave a 2 mm rib at Y19..21. The last move crosses
    // it between the centre and the old diagonal probes of the tool disc.
    tmp(
        name,
        &format!(
            "%\nO0100\nG21\nG90 G17 G94 G54 G40 G49 G80\nT1 M6\nG43 H1\nS8000 M3\n\
G0 X-10. Y14. Z10.\nG0 Z-5.\nG1 X50. F600.\nG0 Z10.\nG0 X-10. Y26.\nG0 Z-5.\nG1 X50. F600.\nG0 Z10.\nG0 X-10. Y18.5\nG0 Z-3.\n{crossing} X50.\nM30\n%\n"
        ),
    )
}

#[test]
fn check_detects_a_rapid_through_a_rib_between_probe_offsets() {
    let nc = rib_program("rapid-rib.nc", "G0");
    let o = check(&[
        &nc,
        "--dialect",
        "fanuc",
        "--stock",
        "0,0,-10,40,40,0",
        "--tools",
        "T1=10",
        "--cell",
        "0.25",
    ]);
    let out = text(&o);
    assert_eq!(o.status.code(), Some(2), "{out}");
    assert!(
        out.contains("FAIL        stock: line 18: the rapid runs T1 through material"),
        "{out}"
    );
    assert!(!out.contains("PASS        stock:"), "{out}");
}

#[test]
fn check_detects_a_holder_on_a_rib_between_probe_offsets() {
    check_band_on_rib("holder", "T1=10:flute=1:holder=10x10");
}

#[test]
fn check_detects_a_shank_on_a_rib_between_probe_offsets() {
    check_band_on_rib("shank", "T1=10:flute=1:shank=10x1:holder=10x10");
}

fn check_band_on_rib(band: &str, tool: &str) {
    let nc = rib_program(&format!("{band}-rib.nc"), "G1");
    let o = check(&[
        &nc,
        "--dialect",
        "fanuc",
        "--stock",
        "0,0,-10,40,40,0",
        "--tools",
        tool,
        "--cell",
        "0.25",
    ]);
    let out = text(&o);
    assert_eq!(o.status.code(), Some(2), "{out}");
    assert!(
        out.contains(&format!(
            "FAIL        holder law: line 18: the {band} of T1 meets material"
        )),
        "{out}"
    );
}

#[test]
fn check_rejects_a_tab_separated_inch_word_with_an_mm_only_post() {
    let nc = tmp("inch-tab.nc", &program("").replace("G21\n", "G\t20\nG21\n"));
    let (post, mch) = (at("assets/posts/carvera.cps"), tree_mch());
    let o = check(&[
        &nc, "--post", &post, "--dialect", "fanuc", "--machine", &mch,
        "--stock", STOCK, "--tools", TOOLS, "--wcs", "G54=0,0,50",
    ]);
    let out = text(&o);
    assert_eq!(o.status.code(), Some(2), "{out}");
    assert!(out.contains("FAIL        post: the program states G20 (inch), and carvera.cps writes mm programs only"), "{out}");
}

/// A program that rapids to `z` beside the stock and then runs `crossing`.
fn bottom_program(name: &str, z: &str, crossing: &str) -> String {
    tmp(name, &format!("%\nO0100\nG21 G90 G54\nT1 M6\nG0 X-10. Y0. Z{z}\n{crossing}\nM30\n%\n"))
}

#[test]
fn check_fails_a_tool_body_through_the_stock_when_the_tip_is_under_the_bottom() {
    // The tip is under the stock bottom. The flute or shank above it
    // crosses the whole stock, so line 6 must fail.
    let rapid = bottom_program("bottom-rapid.nc", "-15.", "G0 X10.");
    let shank = bottom_program("bottom-shank.nc", "-15.", "G1 X10. F100.");
    let sheet = bottom_program("bottom-sheet.nc", "-5.", "G0 X10.");
    let cases = [
        (&rapid, "-5,-5,-10,5,5,0", "T1=6:flute=25:holder=40x50", "FAIL        stock: line 6: the rapid runs T1 through material"),
        (&shank, "-5,-5,-10,5,5,0", "T1=6:flute=3:shank=6x30:holder=40x50", "FAIL        holder law: line 6: the shank of T1 meets material"),
        (&sheet, "-2,-2,-1,2,2,0", "T1=1:flute=20:holder=2x5", "FAIL        stock: line 6: the rapid runs T1 through material"),
        (&sheet, "-2,-2,-8,2,2,0", "T1=1:flute=20:holder=2x5", "FAIL        stock: line 6: the rapid runs T1 through material"),
    ];
    for (nc, stock, tools, finding) in cases {
        let o = check(&[nc.as_str(), "--dialect", "fanuc", "--stock", stock, "--tools", tools]);
        let out = text(&o);
        assert_eq!(o.status.code(), Some(2), "{stock} {tools}:\n{out}");
        assert!(out.contains(finding), "{stock} {tools}:\n{out}");
    }
    let o = check(&[&sheet, "--dialect", "fanuc", "--stock", "-2,-2,-1,2,2,0", "--tools", "T1=1:flute=20:holder=2x5", "--cell", "1"]);
    let out = text(&o);
    assert_eq!(o.status.code(), Some(3), "{out}");
    assert!(out.contains("NOT JUDGED  stock: the stock thickness is too small"), "{out}");
}

#[test]
fn check_passes_a_rapid_under_the_bottom_along_a_through_cut() {
    // Line 8 cuts a slot through the 1 mm sheet. Line 9 rapids back in
    // that slot with the tip under the bottom: no material is left there.
    // `S8000 M3` keeps the cut a running-spindle cut (#7966).
    let nc = tmp(
        "through-cut.nc",
        "%\nO0100\nG21 G90 G54\nT1 M6\nS8000 M3\nG0 X-30. Y0. Z5.\nG0 Z-2.\nG1 X30. F600.\nG0 X-30.\nG0 Z5.\nM30\n%\n",
    );
    let o = check(&[&nc, "--dialect", "fanuc", "--stock", "-20,-20,-1,20,20,0", "--tools", "T1=6:flute=20:holder=10x5"]);
    let out = text(&o);
    assert!(out.contains("PASS        stock: "), "{out}");
    assert!(out.contains("PASS        holder law: "), "{out}");
    assert!(!out.contains("FAIL"), "{out}");
}

#[test]
fn check_reports_unjudged_when_the_disc_probe_exceeds_its_work_limit() {
    let nc = tmp("disc-limit.nc", "%\nO0100\nG21 G90 G54\nT1 M6\nG0 X-22. Y0.5 Z-0.5\nM30\n%\n");
    let run = |nc: &str, tools: &str| {
        check(&[nc, "--dialect", "fanuc", "--stock", "0,0,-1,1,1,0", "--tools", tools, "--cell", "0.024"])
    };
    let o = run(&nc, "T1=0.1:flute=0.1:holder=40x50");
    let out = text(&o);
    assert_eq!(o.status.code(), Some(3), "{out}");
    assert!(out.contains("NOT JUDGED  holder law: line 5: the disc probe exceeds its work limit"), "{out}");
    assert!(!out.contains("PASS        holder law:"), "{out}");

    // The rapid endpoint is in stock. The holder plane is too close to
    // the top to establish contact at the center before the budget runs out.
    let nc = tmp("disc-limit-hit.nc", "%\nO0100\nG21 G90 G54\nT1 M6\nG0 X0.5 Y0.5 Z-0.5\nM30\n%\n");
    let o = run(&nc, "T1=0.1:flute=0.495:holder=40x50");
    let out = text(&o);
    assert_eq!(o.status.code(), Some(2), "{out}");
    assert!(out.contains("FAIL        stock: line 5: the rapid runs T1 through material"), "{out}");
    assert!(out.contains("NOT JUDGED  holder law: line 5: the disc probe exceeds its work limit"), "{out}");
}

/// #2587: the findings of a run as data, read from the lib: `judge` on the
/// arguments that `run` of this file passes to the binary.
fn judged(name: &str, extra: &str, stock: &str) -> (camcraft_simview::check::report::Report, String) {
    use camcraft_simview::check::{args, judge};
    let nc = tmp(name, &program(extra));
    let (post, mch) = (at("assets/posts/fanuc.cps"), tree_mch());
    let raw: Vec<String> = [&nc, "--post", &post, "--machine", &mch, "--stock", stock, "--tools", TOOLS, "--wcs", "G54=0,0,50"]
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
    let Ok(args::Parsed::Run(a)) = args::parse(&raw) else { panic!("the arguments parse") };
    let report = judge(&a).expect("the inputs are good");
    // The binary prints the same text, the result line last.
    let printed = String::from_utf8_lossy(&check(&raw.iter().map(String::as_str).collect::<Vec<_>>()).stdout).into_owned();
    (report, printed)
}

#[test]
fn findings_are_data_with_kind_check_line_and_message() {
    use camcraft_simview::check::report::{Kind, NcLines};
    let (report, printed) = judged("travel-data.nc", "G0 Z10.\nG0 X350.\n", STOCK);
    assert_eq!(report.exit_code(), 2);
    let fails: Vec<_> = report.findings().iter().filter(|f| f.kind == Kind::Fail).collect();
    assert_eq!(fails.len(), 1, "{fails:?}");
    let f = fails[0];
    assert_eq!(f.check.as_deref(), Some("machine limits"));
    assert_eq!(f.lines, Some(NcLines::One(13)));
    assert_eq!(f.lines.as_ref().and_then(NcLines::first), Some(13));
    assert_eq!(f.at, None, "a limit finding states no position");
    assert_eq!(f.message, "line 13: the move reaches 350.000 in X, the stroke is -300.000..300.000");
    // The first finding is the program note, which names no check.
    assert_eq!(report.findings()[0].kind, Kind::Note);
    assert_eq!(report.findings()[0].check, None);
    // The text report is a formatter over the findings, byte for byte.
    let lines: Vec<String> = report.findings().iter().map(|f| f.text()).collect();
    assert_eq!(report.text(), format!("{}\nresult: FAILED", lines.join("\n")));
    assert_eq!(printed, format!("{}\n", report.text()));
}

#[test]
fn findings_of_a_hit_carry_the_position_and_its_frame() {
    use camcraft_simview::check::report::{Frame, Kind, NcLines};
    // The machine-part collision of line 12 (see above): machine X30 Y0.
    let (report, printed) = judged("crash-data.nc", "G1 Z-60. F300.\n", "-40,-20,-80,40,20,0");
    assert_eq!(printed, format!("{}\n", report.text()));
    let of = |check: &str| report.findings().iter().find(|f| f.kind == Kind::Fail && f.check.as_deref() == Some(check)).cloned();
    let model = of("machine model").expect("the model check fails");
    assert_eq!(model.lines, Some(NcLines::One(12)));
    let at = model.at.expect("a collision has a position");
    assert_eq!(at.frame, Frame::Machine, "{model:?}");
    assert!((at.x - 30.0).abs() < 1e-3 && at.y.abs() < 1e-3, "{model:?}");
    let holder = of("holder law").expect("the holder law fails");
    let at = holder.at.expect("a holder hit has a position");
    assert_eq!(at.frame, Frame::Stock, "{holder:?}");
    assert!((at.x - 30.0).abs() < 1e-9 && at.y.abs() < 1e-9 && at.z < -2.0, "{holder:?}");
    // The rapid of line 12 through material, in the frame of --stock.
    let (report, _) = judged("rapid-data.nc", "G0 Z-3.\n", STOCK);
    let stock = report.findings().iter().find(|f| f.check.as_deref() == Some("stock") && f.kind == Kind::Fail).expect("stock fails");
    assert_eq!(stock.lines, Some(NcLines::One(12)));
    assert_eq!(stock.at.map(|p| p.frame), Some(Frame::Stock));
}

#[test]
fn nc_lines_are_read_only_from_the_one_form_that_the_checks_write() {
    use camcraft_simview::check::report::NcLines;
    let of = NcLines::of_message;
    assert_eq!(of("line 13: the move reaches"), Some(NcLines::One(13)));
    assert_eq!(of("lines 4-9: cut at A90"), Some(NcLines::Block(4, 9)));
    assert_eq!(of("lines 4-9 (G55): the machine positions"), Some(NcLines::Block(4, 9)));
    assert_eq!(of("lines 3, 5, 7: a G28 move"), Some(NcLines::List(vec![3, 5, 7])));
    assert_eq!(NcLines::List(vec![3, 5]).first(), Some(3));
    // No line is guessed: other text, line 0, a reversed block.
    for m in ["the stock box does not build: x", "line 0: x", "lines 9-4: x", "line 12 of 40", "lines : x", "outline 3: x"] {
        assert_eq!(of(m), None, "{m}");
    }
}
