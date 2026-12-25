//! #2588 (slice 2): `camcraft-sim check --job` takes the stock, the tools, the workholding
//! and the work offset from a sim job, maps them into the program's frame, and never passes
//! what the job does not state exactly.
//!
//! Gate map: covers camcraft-simview src/check/job.
//!
//! Provenance: our own jobs, meshes and programs in the public bundle layout.

use std::path::{Path, PathBuf};
use std::process::Output;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::{at, check, program, text, tmp, tree_mch, STOCK, TOOLS};

/// The work offset origin of the jobs, in the setup frame: nothing is zero.
const ORIGIN: [f64; 3] = [100.0, -40.0, 25.0];
/// [`STOCK`] as numbers.
const BOX: [f64; 6] = [-40.0, -20.0, -10.0, 40.0, 20.0, 0.0];
const HOLDER: &str = r#""holder":{"segments":[{"height_mm":50,"dia_lower_mm":40,"dia_upper_mm":40}]}"#;
/// The fixture of the frame tests, in program coordinates.
const JAW: [f64; 6] = [45.0, -20.0, -10.0, 55.0, 20.0, 0.0];
/// A rapid from the slot end through the stock into [`JAW`] (line 13).
const CRASH: &str = "G0 Z-2.\nG0 X50.\nG0 Z10.\n";

pub(super) fn fresh(tag: &str) -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("cc-simview-job-{tag}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    dir
}

/// The 12 outward triangles of a box given in program coordinates, in the setup frame.
fn boxed(b: [f64; 6]) -> Vec<[[f64; 3]; 3]> {
    let c = |i: usize| [0, 1, 2].map(|k| b[k + if i >> k & 1 == 1 { 3 } else { 0 }] + ORIGIN[k]);
    [[0, 4, 6, 2], [1, 3, 7, 5], [0, 1, 5, 4], [2, 6, 7, 3], [0, 2, 3, 1], [4, 5, 7, 6]]
        .iter()
        .flat_map(|q| [[c(q[0]), c(q[1]), c(q[2])], [c(q[0]), c(q[2]), c(q[3])]])
        .collect()
}

fn stl(tris: &[[[f64; 3]; 3]]) -> Vec<u8> {
    let mut out = vec![b'b'; 80];
    out.extend_from_slice(&u32::try_from(tris.len()).expect("few").to_le_bytes());
    for t in tris {
        out.extend_from_slice(&[0; 12]);
        for v in t {
            for x in v {
                out.extend_from_slice(&(*x as f32).to_le_bytes());
            }
        }
        out.extend_from_slice(&0u16.to_le_bytes());
    }
    out
}

/// A tool record; `more` holds the stick-out, shank and holder fields.
pub(super) fn tool(number: &str, dia: f64, corner: f64, more: &str) -> String {
    format!(r#"{{"number":{number},"dia_mm":{dia},"corner_radius_mm":{corner},"flute_length_mm":20{more}}}"#)
}

/// The tool of [`TOOLS`].
pub(super) fn t1() -> String {
    tool("1", 10.0, 0.0, &format!(r#","stickout_mm":20,{HOLDER}"#))
}

/// The analytic stock of a box or cylinder given in program coordinates.
pub(super) fn analytic(shape: &str, b: [f64; 6]) -> String {
    let lo = [0, 1, 2].map(|k| b[k] + ORIGIN[k]);
    let hi = [0, 1, 2].map(|k| b[k + 3] + ORIGIN[k]);
    let axis = if shape == "cylindrical" { r#","cyl_axis":[0,0,1]"# } else { "" };
    format!(
        r#""stock_source":"analytic","analytic_stock":{{"shape":"{shape}","units":"mm","size_mm":{{"x":{},"y":{},"z":{}}},"extents_mm":{{"min":{lo:?},"max":{hi:?}}}{axis}}}"#,
        hi[0] - lo[0],
        hi[1] - lo[1],
        hi[2] - lo[2]
    )
}

#[derive(Clone)]
pub(super) struct Job {
    pub(super) frame: &'static str,
    pub(super) offsets: Vec<&'static str>,
    pub(super) stock: String,
    pub(super) tools: Vec<String>,
    /// Each solid as STL bytes.
    pub(super) solids: Vec<Vec<u8>>,
    /// More manifest fields, each ending with a comma.
    pub(super) more: String,
}

pub(super) fn job() -> Job {
    Job {
        frame: "setup",
        offsets: vec!["G54"],
        stock: analytic("rectangular", BOX),
        tools: vec![t1()],
        solids: vec![stl(&boxed(JAW))],
        more: r#""fixture_status":"complete","#.to_owned(),
    }
}

impl Job {
    pub(super) fn write(&self) -> String {
        let dir = fresh("job");
        let part = stl(&boxed([-1.0, -1.0, -2.0, 1.0, 1.0, -1.0]));
        std::fs::write(dir.join("part.stl"), &part).expect("part");
        std::fs::write(dir.join("program.nc"), "M30\n").expect("nc");
        std::fs::write(dir.join("tools.json"), format!(r#"{{"units":"mm","tools":[{}]}}"#, self.tools.join(","))).expect("tools");
        std::fs::create_dir_all(dir.join("workholding")).expect("workholding");
        let mut listed = Vec::new();
        for (i, bytes) in self.solids.iter().enumerate() {
            let file = format!("workholding/{i:02}.stl");
            std::fs::write(dir.join(&file), bytes).expect("solid");
            listed.push(format!(r#"{{"file":"{file}","bytes":{}}}"#, bytes.len()));
        }
        let frames: Vec<String> = self
            .offsets
            .iter()
            .map(|g| format!(r#""{g}":{{"origin":{ORIGIN:?},"x_axis":[1,0,0],"y_axis":[0,1,0],"z_axis":[0,0,1]}}"#))
            .collect();
        let setup = format!(
            r#"{{"units":"mm","wcs_frames":{{{}}},"sim_bundle":{{"schema":"camcraft.sim-bundle.v1","frame":"{}",{}"part":{{"file":"part.stl"}},{},"workholding":[{}],"toolpath":{{"nc":{{"file":"program.nc"}}}}}}}}"#,
            frames.join(","),
            self.frame,
            self.more,
            self.stock,
            listed.join(",")
        );
        std::fs::write(dir.join("setup.json"), setup).expect("setup");
        dir.to_string_lossy().into_owned()
    }

    fn run(&self, nc: &str) -> (Option<i32>, String) {
        run(&self.write(), nc, &[])
    }
}

pub(super) fn nc(body: &str) -> String {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    tmp(&format!("job-{}.nc", NEXT.fetch_add(1, Ordering::Relaxed)), body)
}

pub(super) fn run(job: &str, body: &str, more: &[&str]) -> (Option<i32>, String) {
    let nc = nc(body);
    let mut args = vec![nc.as_str(), "--job", job, "--dialect", "fanuc"];
    args.extend_from_slice(more);
    let o = check(&args);
    (o.status.code(), text(&o))
}

/// The verdict lines of a run: no notes, and one word for what a fixture hit strikes.
fn verdicts(o: &Output) -> Vec<String> {
    String::from_utf8_lossy(&o.stdout)
        .lines()
        .filter(|l| !l.starts_with("note") && !l.starts_with("PASS        fixture law"))
        .map(|l| l.replace("a fixture box", "X").replace("the job's workholding", "X"))
        .collect()
}

#[test]
fn a_job_with_an_offset_origin_judges_as_the_same_check_in_program_coordinates() {
    let dir = job().write();
    let (post, mch) = (at("assets/posts/fanuc.cps"), tree_mch());
    let jaw = JAW.map(|v| v.to_string()).join(",");
    let common = ["--post", &post, "--machine", &mch, "--wcs", "G54=0,0,50", "--start", "-30,0,100"];
    // #7967: the job does not state that T1 cuts at its centre, so the T map of the same
    // check does not either, and the plunge of the program is the one thing not judged.
    let tools = TOOLS.replace(":center-cut", "");
    for (extra, code) in [("", 3), (CRASH, 2), ("G0 Z-5.\nG0 Y10.\nG0 Z10.\n", 2)] {
        let file = nc(&program(extra));
        let by_job: Vec<&str> = [&[file.as_str(), "--job", &dir][..], &common].concat();
        let by_hand: Vec<&str> =
            [&[file.as_str(), "--stock", STOCK, "--tools", &tools, "--fixture", &jaw][..], &common].concat();
        let (a, b) = (check(&by_job), check(&by_hand));
        assert_eq!(a.status.code(), Some(code), "{}", text(&a));
        assert_eq!(b.status.code(), Some(code), "{}", text(&b));
        assert_eq!(verdicts(&a), verdicts(&b), "{}{}", text(&a), text(&b));
        let out = text(&a);
        assert!(out.contains("the job's part model and planned toolpaths are NOT compared"), "{out}");
        assert!(out.contains("tools.json states no tool kind for T1: judged as an end, ball or bull mill"), "{out}");
        assert!(out.contains("job stock: box X-40.000..40.000 Y-20.000..20.000 Z-10.000..0.000"), "{out}");
        if extra == CRASH {
            assert!(out.contains("FAIL        stock: line 13: the rapid runs T1 through material"), "{out}");
            assert!(out.contains("FAIL        fixture law: line 13: the tool on a rapid of T1 strikes the job's workholding"), "{out}");
        }
        if code == 3 {
            assert!(out.contains("PASS        fixture law: 5 moves clear of 1 workholding solids of the job"), "{out}");
            let open: Vec<&str> = out.lines().filter(|l| l.starts_with("NOT JUDGED")).collect();
            assert!(matches!(open[..], [l] if l.contains("  entry: line ") && l.contains("if it cuts at its centre")), "{out}");
            assert!(!out.contains("FAIL"), "{out}");
        }
    }
}

#[test]
fn a_bull_nose_leaves_the_corner_that_a_flat_end_removes() {
    // T1 (10 mm) cuts a slot at Z-4. T2 (2 mm) then rapids along the slot's side at
    // Y3.9 Z-3.9: clear behind a flat end, in the 3 mm corner fillet of a bull nose.
    let body = program("").replace("Z-2. F300.", "Z-4. F300.").replace(
        "G0 Z10.\nM5",
        "G0 Z10.\nT2 M6\nS8000 M3\nG0 X-20. Y3.9\nG0 Z-3.9\nG0 X20.\nG0 Z10.\nM5",
    );
    let t2 = tool("2", 2.0, 0.0, &format!(r#","stickout_mm":20,{HOLDER}"#));
    let cutter = |corner| {
        let t1 = tool("1", 10.0, corner, &format!(r#","stickout_mm":20,{HOLDER}"#));
        Job { tools: vec![t1, t2.clone()], solids: vec![], ..job() }.run(&body)
    };
    let (_, flat) = cutter(0.0);
    assert!(flat.contains("PASS        stock: ") && !flat.contains("FAIL"), "{flat}");
    let (code, bull) = cutter(3.0);
    assert_eq!(code, Some(2), "{bull}");
    assert!(bull.contains("FAIL        stock: line 1") && bull.contains("the rapid runs T2 through material"), "{bull}");
}

/// Two jaws in one closed mesh, with a 20 mm gap from X60 to X80.
fn jaws() -> Vec<[[f64; 3]; 3]> {
    let mut tris = boxed([50.0, -20.0, -10.0, 60.0, 20.0, 0.0]);
    tris.extend(boxed([80.0, -20.0, -10.0, 90.0, 20.0, 0.0]));
    tris
}

#[test]
fn a_closed_fixture_mesh_clears_its_gap_and_fails_on_its_steel() {
    let gap = program("G0 Z10.\nG0 X70.\nG0 Z-5.\nG0 Z10.\n");
    let meshed = Job { solids: vec![stl(&jaws())], ..job() };
    let (code, out) = meshed.run(&gap);
    assert!(out.contains("PASS        fixture law: ") && !out.contains("FAIL        fixture"), "{code:?} {out}");
    // Line 14 is the rapid down, moved onto the first jaw.
    let (code, out) = meshed.run(&program("G0 Z10.\nG0 X55.\nG0 Z-5.\nG0 Z10.\n"));
    assert_eq!(code, Some(2), "{out}");
    assert!(out.contains("FAIL        fixture law: line 14: the tool on a rapid of T1 strikes the job's workholding"), "{out}");
    // A mesh that is not closed is its box: the gap is steel again.
    let mut open = jaws();
    open.pop();
    let (code, out) = Job { solids: vec![stl(&open)], ..job() }.run(&gap);
    assert_eq!(code, Some(2), "{out}");
    assert!(out.contains("FAIL        fixture law: line 14: "), "{out}");
}

#[test]
fn a_workholding_list_that_is_not_whole_is_never_a_pass() {
    let clear = program("");
    let unlisted = {
        let dir = job().write();
        std::fs::write(Path::new(&dir).join("workholding/extra.stl"), stl(&jaws())).expect("extra");
        run(&dir, &clear, &[])
    };
    let status = |more: &str| Job { more: more.to_owned(), ..job() }.run(&clear);
    let cases = [
        (status(r#""fixture_status":"partial","#), "the job's fixture_status is partial"),
        (status(r#""fixture_status":"complete","failures":[{"why":"x"}],"#), "the job records 1 export failures"),
        (status(r#""fixture_status":"complete","gaps":["the clamp is missing"],"#), "the job records the gaps: the clamp is missing"),
        (unlisted, "the job does not list the workholding files workholding/extra.stl"),
        (Job { solids: vec![], ..job() }.run(&clear), "the job lists no workholding"),
    ];
    for ((code, out), why) in cases {
        assert_eq!(code, Some(3), "{out}");
        assert!(out.contains(&format!("NOT JUDGED  fixture law: {why}")), "{why}: {out}");
        assert!(!out.contains("PASS        fixture law"), "{out}");
    }
    let (code, out) = status(r#""fixture_status":"partial","#);
    assert_eq!(code, Some(3), "{out}");
    let partial = Job { more: r#""fixture_status":"partial","#.to_owned(), ..job() };
    let (code, hit) = partial.run(&program(CRASH));
    assert_eq!(code, Some(2), "{hit}");
    assert!(hit.contains("FAIL        fixture law: line 13: ") && hit.contains("NOT JUDGED  fixture law: the job's fixture_status is partial"), "{hit}");
}

#[test]
fn a_mesh_stock_is_not_judged() {
    let dir = Job { stock: r#""stock_source":"mesh","stock":{"file":"part.stl"}"#.to_owned(), ..job() }.write();
    let (code, out) = run(&dir, &program(CRASH), &[]);
    assert_eq!(code, Some(2), "the fixture hit stands: {out}");
    for check in ["stock", "holder law", "spindle", "entry"] {
        assert!(out.contains(&format!("NOT JUDGED  {check}: the job states its stock as a mesh (part.stl)")), "{out}");
    }
    assert!(!out.contains("PASS        stock") && !out.contains("FAIL        stock"), "{out}");
    let (code, out) = run(&dir, &program(""), &[]);
    assert_eq!(code, Some(3), "{out}");
}

#[test]
fn an_analytic_stock_that_does_not_agree_with_itself_is_not_judged() {
    let stock = analytic("rectangular", BOX).replace(r#""x":80"#, r#""x":60"#);
    let (code, out) = Job { stock, ..job() }.run(&program(""));
    assert_eq!(code, Some(3), "{out}");
    assert!(out.contains("NOT JUDGED  stock: the job's stock size_mm, top_z_mm and extents_mm do not agree"), "{out}");
}

#[test]
fn a_round_stock_is_judged_as_a_cylinder_not_as_its_box() {
    let stock = analytic("cylindrical", [-20.0, -20.0, -10.0, 20.0, 20.0, 0.0]);
    let round = Job { stock, tools: vec![tool("1", 2.0, 0.0, &format!(r#","stickout_mm":20,{HOLDER}"#))], solids: vec![], ..job() };
    let body = |x: f64, y: f64| {
        format!("%\nG21\nG90 G54\nT1 M6\nS8000 M3\nG0 X{x}. Y{y}. Z10.\nG0 Z-5.\nG0 Z10.\nM30\n%\n")
    };
    // (18, 18) is inside the box of the disc and 5 mm off the disc.
    let (_, corner) = round.run(&body(18.0, 18.0));
    assert!(corner.contains("PASS        stock: ") && corner.contains("job stock: upright cylinder"), "{corner}");
    let (code, inside) = round.run(&body(12.0, 12.0));
    assert_eq!(code, Some(2), "{inside}");
    assert!(inside.contains("FAIL        stock: line 7: the rapid runs T1 through material"), "{inside}");
}

#[test]
fn a_tool_without_a_full_holder_stack_is_not_judged_for_the_laws_that_need_it() {
    let cases = [
        (String::new(), "the job states no stick-out"),
        (r#","stickout_mm":20"#.to_owned(), "the job states no holder"),
        (format!(r#","stickout_mm":35,{HOLDER}"#), "the job states no shank diameter"),
        (r#","stickout_mm":20,"holder":{"segments":[{"height_mm":50}]}"#.to_owned(), "a holder segment of the job states no height or diameter"),
        (
            format!(r#","stickout_mm":20,"holder_length_mm":80,{HOLDER}"#),
            "the holder segments of the job are smaller than the holder size that it states",
        ),
    ];
    for (more, why) in cases {
        let (code, out) = Job { tools: vec![tool("1", 10.0, 0.0, &more)], ..job() }.run(&program(""));
        assert_eq!(code, Some(3), "{out}");
        assert!(out.contains(&format!("NOT JUDGED  holder law: T1: {why}")), "{why}: {out}");
        assert!(out.contains("NOT JUDGED  fixture law: lines 8-12: T1: "), "{why}: {out}");
        assert!(!out.contains("PASS        holder law") && !out.contains("PASS        fixture law"), "{out}");
    }
}

#[test]
fn holder_segments_are_judged_one_by_one() {
    // A 12 mm nose for 30 mm, then a 60 mm flange. Flute 20, so the flange starts 50 mm
    // over the tip.
    let segments = r#","stickout_mm":20,"holder":{"name":"assumed (machine default)","segments":[{"height_mm":30,"dia_lower_mm":12,"dia_upper_mm":12},{"height_mm":20,"dia_lower_mm":50,"dia_upper_mm":60}]}"#;
    // A post from Z0 to Z28 at X8..X12 past the slot end: beside the nose, under the flange.
    let post = |top: f64| stl(&boxed([38.0, -2.0, 0.0, 42.0, 2.0, top]));
    let job = |top| Job { tools: vec![tool("1", 10.0, 0.0, segments)], solids: vec![post(top)], stock: analytic("rectangular", BOX), ..job() };
    let body = program("G0 Z2.\nG1 Z-2. F300.\n").replace("X30.", "X31.");
    // The nose (radius 6 at X31) stays short of X38; the flange (radius 30) starts at Z48.
    let (_, out) = job(28.0).run(&body);
    assert!(out.contains("PASS        fixture law: ") && !out.contains("FAIL"), "{out}");
    assert!(out.contains("T1: the holder is assumed (machine default), not a modelled one"), "{out}");
    assert!(out.contains("T1: a tapered holder segment is judged as a cylinder of its larger diameter"), "{out}");
    let (code, out) = job(60.0).run(&body);
    assert_eq!(code, Some(2), "{out}");
    assert!(out.contains("the holder of T1 strikes the job's workholding"), "{out}");
}

#[test]
fn a_program_that_leaves_the_job_frame_is_refused_by_line() {
    let dir = job().write();
    let cases = [
        (program("G55\nG0 X0. Y0. Z10.\n"), "line 13: the program uses G55, and the job states G54 only"),
        (program("G10 L2 P1 X1.\n"), "line 12: G10 writes or shifts a work offset"),
        (program("G92 X0.\n"), "line 12: G92 writes or shifts a work offset"),
        (program("G52 X5.\n"), "line 12: G52 writes or shifts a work offset"),
        (program("T7 M6\nG0 Z20.\n"), "the program uses T7, and the job does not state it"),
    ];
    for (body, why) in cases {
        let (code, out) = run(&dir, &body, &[]);
        assert_eq!(code, Some(1), "{out}");
        assert!(out.contains(why), "{why}: {out}");
    }
    let (code, out) = Job { offsets: vec!["G55"], ..job() }.run(&program(""));
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("line 8: the program uses G54, and the job states G55 only"), "{out}");
}

#[test]
fn a_job_that_cannot_be_placed_is_refused_by_name() {
    let with = |tools: Vec<String>| Job { tools, ..job() };
    let cases = [
        (Job { frame: "world", ..job() }, "the manifest frame is \"world\", not \"setup\""),
        (Job { offsets: vec!["G54", "G55"], ..job() }, "wcs_frames states 2 work offsets, and a job holds one"),
        (Job { offsets: vec![], ..job() }, "wcs_frames states 0 work offsets"),
        (with(vec![t1(), t1()]), "tools.json lists T1 two times"),
        (with(vec![t1(), tool("null", 4.0, 0.0, "")]), "has no tool number"),
        (with(vec![t1().replace(r#""corner_radius_mm":0,"#, "")]), "T1 states no corner radius"),
        (with(vec![t1().replace(r#""corner_radius_mm":0,"#, r#""corner_radius_mm":6,"#)]), "corner radius over half its diameter"),
        (with(vec![t1().replace(r#""dia_mm":10,"#, "")]), "T1 states no diameter"),
    ];
    for (job, why) in cases {
        let (code, out) = job.run(&program(""));
        assert_eq!(code, Some(1), "{out}");
        assert!(out.contains(why), "{why}: {out}");
    }
    let (code, out) = run("no-such-job", &program(""), &[]);
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("--job no-such-job: not a sim job directory, and not a .cc or .camproj project"), "{out}");
}

#[test]
fn an_a_word_with_a_job_is_refused_with_no_hint_of_a_flag_that_a_job_refuses() {
    let body = "G21 G90 G17\nG54\nT1 M6\nS8000 M3\nG0 X0. Y0. Z10.\nG0 A90.\nM30\n";
    let (code, out) = run(&job().write(), body, &[]);
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("rotary axis word 'A'") && !out.contains("--indexed-a"), "{out}");
}
