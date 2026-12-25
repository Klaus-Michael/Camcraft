//! #8143: the chip check judges the number that the program writes as F. A
//! drill's F is its plunge feed; a ladder's entry, a finish pass and a boundary
//! pass can state their own. The table names each kind; a kind without a row
//! fails here (and `chip_pair::feeds::posted` does not compile without an arm).
//! The generators are read by `feeds::unlisted`: over the shipped projects
//! here, and in the suites that generate the kinds that no project shows
//! (`setup_align_multiaxis`, `setup_align_2d_kinds`, `v_carve_op`,
//! `mcp_multiaxis_deburr`). A submodule of `stock_material_in_force`.
//! Provenance: our own tests over our own commands and example projects.

use super::*;
use camcraft_app::chip_pair::{self, feeds};
use camcraft_app::drilling::Hole;
use camcraft_app::geo2d::Point2;
use camcraft_app::machining3d::Entry3D;
use std::path::Path;

/// The program that posts now, as text.
fn posted_nc(w: &World, tag: &str) -> Result<String, String> {
    let nc = std::env::temp_dir().join(format!("cc8143-feed-{}-{tag}.nc", std::process::id()));
    camcraft_app::posting::post_setup(w, &nc)?;
    let text = std::fs::read_to_string(&nc).expect("the NC file");
    let _ = std::fs::remove_file(&nc);
    Ok(text)
}

/// The F words of a program, each value once.
fn f_words(nc: &str) -> Vec<f64> {
    let mut out: Vec<f64> = Vec::new();
    for word in nc.lines().filter(|l| !l.starts_with('(')).flat_map(str::split_whitespace) {
        if let Some(v) = word.strip_prefix('F').and_then(|v| v.parse().ok())
            && !out.contains(&v)
        {
            out.push(v);
        }
    }
    out
}

/// DR-0680 (HSS) on a hole 8 mm deep, S 300 from the mild steel row.
fn drill_job(feed: f64, plunge: f64) -> World {
    let row = CuttingRow::plain(Some(WorkMaterial::MildSteel), 300.0, 630.0);
    let (w, mut h) = doc_with("DR", Tool { cutting: vec![row], ..drill() }, "Drill", "Drill1");
    h.execute(&w, SetStockMaterial::new(&w, Some(WorkMaterial::MildSteel)).expect("steel stock"));
    let mut p = op_of(&w, "Drill1").params;
    let OpParams::Drill { feed: f, plunge_feed, holes, clearance_z, top_z, .. } = &mut p else { panic!("not a drill") };
    (*f, *plunge_feed) = (feed, plunge);
    (*clearance_z, *top_z) = (Height::fixed(30.0), Height::fixed(22.0));
    *holes = vec![Hole { xy: Point2::new(0.0, 0.0), radius: 3.4, entry_z: 20.0, floor_z: 12.0, through: false, stepped: false }];
    h.execute(&w, camcraft_app::commands::EditOperationParams::new(&w, "Drill1", p).expect("the hole and its feeds"));
    h.execute(&w, GenerateOperation::new(&w, "Drill1").expect("generate"));
    let op = op_of(&w, "Drill1");
    eprintln!("state: feed {feed}, plunge feed {plunge}, S {}, in force {:?}", camcraft_app::posting::posted_rpm_in(&w, &op, &read(&w, "DR")), stock_material::in_force(&w, None));
    w
}

#[test]
fn a_drill_is_judged_at_the_f_word_that_its_cycle_posts() {
    // A right program: F30 at S300 is 0.1 mm/rev, inside 0.1533. The `feed` field (630) is not posted.
    let w = drill_job(630.0, 30.0);
    let nc = posted_nc(&w, "right").expect("F30 at S300 posts");
    assert_eq!(f_words(&nc), [30.0], "{nc}");
    assert!(nc.contains("S300"), "{nc}");
    assert!(chip_pair::problems(&w).is_empty() && chip_pair::warnings(&w).is_empty());
    // Over the table, up to twice it: the post warns, and the F word is the plunge feed.
    let w = drill_job(30.0, 69.0);
    assert_eq!(f_words(&posted_nc(&w, "warn").expect("x1.50 posts")), [69.0]);
    let warned = chip_pair::warnings(&w);
    assert!(warned.len() == 1 && warned[0].message.starts_with("Drill1: plunge feed 69 at 300 rpm") && warned[0].message.contains("(x1.50)"), "{warned:?}");
    // The silent program of the review: F630 at S300 is 2.1 mm/rev.
    let w = drill_job(30.0, 630.0);
    let said = posted_nc(&w, "wrong").expect_err("2.1 mm/rev is refused");
    assert!(said.contains("Drill1: plunge feed 630 at 300 rpm is 2.1000 mm/rev"), "{said}");
}

#[test]
fn the_drill_suggestion_and_the_rows_land_in_the_feed_that_posts() {
    let w = drill_job(30.0, 69.0);
    let mut h = History::default();
    let s = cutting::suggest(&w, "Drill1").expect("a suggestion");
    h.execute(&w, camcraft_app::commands::ApplyCuttingData::new(&w, "Drill1").expect("apply"));
    assert_eq!(camcraft_app::cutting_hole::hole_feed(&op_of(&w, "Drill1").params), Some(s.feed), "the Feeds tab reads the posted feed");
    h.execute(&w, GenerateOperation::new(&w, "Drill1").expect("regenerate"));
    assert_eq!(f_words(&posted_nc(&w, "suggested").expect("the suggestion posts")), [s.feed]);
    assert!(chip_pair::warnings(&w).is_empty(), "the suggestion is inside its own table");
}

const PAIR: &[&str] = &["feed", "plunge feed"];
const LADDER: &[&str] = &["feed", "plunge feed", "entry plunge feed", "ramp entry feed", "lead-in feed"];

/// Each kind and the feeds that the check reads: with every optional feed stated.
const KINDS: [(&str, &[&str]); 52] = [
    ("Face", PAIR),
    ("2D Contour", &["feed", "plunge feed", "entry plunge feed", "ramp entry feed", "lead-in feed", "finish feed"]),
    ("2D Pocket", LADDER),
    ("Slot", LADDER),
    ("Trace", PAIR),
    ("2D Adaptive", LADDER),
    ("2D Offset", LADDER),
    ("Engrave", PAIR),
    ("2D Chamfer", PAIR),
    ("Circular", LADDER),
    ("Thread", &[]),
    ("Drill", &["plunge feed"]),
    ("Bore", LADDER),
    ("3D Pocket", LADDER),
    ("3D Finish", &["feed", "plunge feed", "boundary feed"]),
    ("Deburr", PAIR),
    ("5-Axis Contour", PAIR),
    ("5-Axis Parallel", PAIR),
    ("Swarf", PAIR),
    ("Advanced Swarf", PAIR),
    ("Rotary Contour", PAIR),
    ("Rotary Parallel", PAIR),
    ("Rotary Offset", LADDER),
    ("Multi-Axis Rough", LADDER),
    ("5-Axis Flow", PAIR),
    ("Multi-Axis Contour", PAIR),
    ("Facing", &[]),
    ("Profile Rough", &[]),
    ("Profile Finish", &[]),
    ("Groove Rough", &[]),
    ("Groove Finish", &[]),
    ("Parting", &[]),
    ("Threading", &[]),
    ("Chamfering", &[]),
    ("Taper Turning", &[]),
    ("Multi-Pass Turning", &[]),
    ("Form Turning", &[]),
    ("Boring", &[]),
    ("Probe", &[]),
    ("Plasma Profile", &[]),
    ("Trochoidal slot", PAIR),
    ("Wire Contour", &[]),
    ("Sinker Burn", &[]),
    ("Sinker Side Burn", &[]),
    ("Slot Undercut", &[]),
    ("V-Carve", PAIR),
    ("Waterjet Profile", &[]),
    ("Multi-Axis Deburr", PAIR),
    ("Rotary Flow", PAIR),
    ("Laser Profile", &[]),
    ("Center Punch", &[]),
    ("Rotary Guided", PAIR),
];

/// State `v` as the feed `what` of `p`.
fn state_feed(p: &mut OpParams, what: &str, v: f64) {
    match what {
        "feed" => *cutting::feed_mut(p).expect("a milling feed") = v,
        "plunge feed" => *plunge_mut(p) = v,
        "entry plunge feed" => p.links_mut().expect("links").approach.plunge_feed = v,
        "ramp entry feed" => p.links_mut().expect("links").approach.ramp_feed = v,
        // A share of the pass feed: no number of its own.
        "lead-in feed" => p.links_mut().expect("links").approach.lead_feed_pct = 50.0,
        "finish feed" => {
            let OpParams::Contour { finish, finish_feed, .. } = p else { panic!("not a contour") };
            *finish = Some(camcraft_app::machining2d::ContourFinish::DEFAULT);
            *finish_feed = Some(v);
        }
        "boundary feed" => {
            let OpParams::Finish3D { boundary_pass, boundary_feed, .. } = p else { panic!("not a 3D finish") };
            (*boundary_pass, *boundary_feed) = (true, Some(v));
        }
        other => panic!("no field for {other}"),
    }
}

fn plunge_mut(p: &mut OpParams) -> &mut f64 {
    match p {
        OpParams::Face { plunge_feed, .. }
        | OpParams::Contour { plunge_feed, .. }
        | OpParams::Pocket { plunge_feed, .. }
        | OpParams::Slot { plunge_feed, .. }
        | OpParams::Trace { plunge_feed, .. }
        | OpParams::Adaptive2D { plunge_feed, .. }
        | OpParams::Offset2D { plunge_feed, .. }
        | OpParams::Engrave { plunge_feed, .. }
        | OpParams::VCarve { plunge_feed, .. }
        | OpParams::Chamfer2D { plunge_feed, .. }
        | OpParams::Circular { plunge_feed, .. }
        | OpParams::TrochoidalSlot { plunge_feed, .. }
        | OpParams::Drill { plunge_feed, .. }
        | OpParams::Bore { plunge_feed, .. }
        | OpParams::Pocket3D { plunge_feed, .. }
        | OpParams::Finish3D { plunge_feed, .. }
        | OpParams::Deburr { plunge_feed, .. }
        | OpParams::MultiAxisDeburr { plunge_feed, .. }
        | OpParams::Contour5D { plunge_feed, .. }
        | OpParams::Parallel5D { plunge_feed, .. }
        | OpParams::Swarf { plunge_feed, .. }
        | OpParams::AdvancedSwarf { plunge_feed, .. }
        | OpParams::RotaryContour { plunge_feed, .. }
        | OpParams::RotaryParallel { plunge_feed, .. }
        | OpParams::RotaryOffset { plunge_feed, .. }
        | OpParams::RotaryFlow { plunge_feed, .. }
        | OpParams::RotaryGuided { plunge_feed, .. }
        | OpParams::MultiAxisRough { plunge_feed, .. }
        | OpParams::Flow5D { plunge_feed, .. }
        | OpParams::MultiAxisContour { plunge_feed, .. } => plunge_feed,
        other => panic!("no plunge feed: {:?}", other.kind()),
    }
}

#[test]
fn every_kind_has_a_row_and_each_of_its_posted_feeds_is_judged() {
    let (w, mut h) = doc_with("EM", Tool { tool_material: Some(ToolMaterial::Carbide), ..catalog_tool("EM-0600-4FL") }, "2D Pocket", "Op1");
    h.execute(&w, SetStockMaterial::new(&w, Some(WorkMaterial::MildSteel)).expect("steel stock"));
    let base = op_of(&w, "Op1");
    assert_eq!(KINDS.len(), KindInfo::ALL.len(), "a new kind needs a row: which feeds does it post?");
    for (label, want) in &KINDS {
        let i = KindInfo::ALL.iter().position(|k| k.label == *label).unwrap_or_else(|| panic!("no kind '{label}'"));
        // Every feed stated, each at 10 mm/min: inside every table.
        let mut quiet = seed_params(i);
        for what in *want {
            state_feed(&mut quiet, what, 10.0);
        }
        let read: Vec<&str> = feeds::posted(&quiet).iter().map(|f| f.what).collect();
        assert_eq!(read, *want, "{label}: the feeds the check reads");
        // A kind that takes a tool of the tables lists its feeds, or says why it does not (Thread and
        // Slot Undercut take none; a kind of the turning, jet and EDM families neither).
        let kinds = KindInfo::ALL[i].tool_kinds;
        let tabulated = kinds.iter().any(|k| cutting::tabulated(*k) || camcraft_app::cutting_hole::tabulated(*k));
        assert_eq!(tabulated, !want.is_empty(), "{label}: a kind that mounts a tabulated tool is judged");
        let Some(tool) = catalog().into_iter().map(|(_, t)| t).find(|t| kinds.contains(&t.kind) && (cutting::tabulated(t.kind) || *label == "Drill" && t.kind == camcraft_app::tools::ToolKind::Drill)) else {
            assert!(!tabulated, "{label}: no catalog tool");
            continue;
        };
        let tool = Tool { tool_material: Some(ToolMaterial::Carbide), flutes: Some(2), rpm: 1000.0, cutting: Vec::new(), ..tool };
        let judge = |p: &OpParams| {
            let op = camcraft_app::schema::Operation { params: p.clone(), ..base.clone() };
            chip_pair::problem(&w, "Op1", &op, &tool, 1000.0)
        };
        assert_eq!(judge(&quiet), None, "{label}: 10 mm/min at 1000 rpm is inside the table");
        for what in want.iter().filter(|w| **w != "lead-in feed") {
            let mut p = quiet.clone();
            state_feed(&mut p, what, 5000.0);
            let said = judge(&p).unwrap_or_else(|| panic!("{label}: {what} 5000 at 1000 rpm is silent"));
            assert!(said.starts_with(&format!("Op1: {what} 5000 at 1000 rpm")), "{label}, {what}: {said}");
        }
    }
}

/// Every `.camproj` under `dir`.
fn projects(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    for e in std::fs::read_dir(dir).expect("a folder").flatten() {
        let p = e.path();
        if p.is_dir() {
            projects(&p, out);
        } else if p.extension().is_some_and(|x| x == "camproj") {
            out.push(p);
        }
    }
}

#[test]
fn the_paths_of_the_shipped_projects_run_only_at_feeds_that_the_check_reads() {
    let mut files = Vec::new();
    projects(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples"), &mut files);
    files.sort();
    let mut seen: Vec<&str> = Vec::new();
    for f in &files {
        let w = new_world();
        camcraft_app::project::load_noted(&w, f).expect("an example project");
        for (name, e) in model::named_entities(&w) {
            let (Some(op), Some(t)) = (model::operation_of(&w, &e), model::toolpath_of(&w, &e)) else { continue };
            // Some examples keep the cache of an earlier writer: it reads out of date and never posts.
            if camcraft_app::operation::status_of(&w, &e) != camcraft_app::operation::OpStatus::Ok {
                continue;
            }
            let label = op.params.kind().info().label;
            let odd = feeds::unlisted(&op.params, &t.path);
            assert!(odd.is_empty(), "{}: {name} ({label}) runs at {odd:?}, which the check does not read: {:?}", f.display(), feeds::posted(&op.params));
            if !t.path.moves.is_empty() && !seen.contains(&label) {
                seen.push(label);
            }
        }
    }
    eprintln!("kinds with a path in {} projects: {seen:?}", files.len());
    for label in ["Face", "2D Contour", "2D Pocket", "Slot", "Trace", "2D Adaptive", "Engrave", "2D Chamfer", "Circular", "Drill", "Bore", "3D Pocket", "3D Finish", "Deburr", "5-Axis Contour", "Swarf", "Rotary Contour", "Rotary Parallel", "Rotary Offset", "5-Axis Flow", "Trochoidal slot", "Rotary Guided"] {
        assert!(seen.contains(&label), "no shipped path of {label}: {seen:?}");
    }
}

/// A pocket of a 6 mm four-flute carbide cutter in mild steel (S 1500, limit 0.04 mm/tooth = 240 mm/min).
fn pocket_job(entry: Entry3D, change: impl Fn(&mut OpParams)) -> World {
    let tool = Tool { cutting: vec![STEEL_ROW], tool_material: Some(ToolMaterial::Carbide), ..catalog_tool("EM-0600-4FL") };
    let (w, mut h) = doc_with("EM", tool, "2D Pocket", "Pocket1");
    h.execute(&w, SetStockMaterial::new(&w, Some(WorkMaterial::MildSteel)).expect("steel stock"));
    let mut p = op_of(&w, "Pocket1").params;
    let OpParams::Pocket { feed, plunge_feed, entry: e, clearance_z, top_z, bottom_z, .. } = &mut p else { panic!("not a pocket") };
    (*feed, *plunge_feed, *e) = (200.0, 60.0, entry);
    (*clearance_z, *top_z, *bottom_z) = (Height::fixed(30.0), Height::fixed(20.0), Height::fixed(18.0));
    change(&mut p);
    h.execute(&w, camcraft_app::commands::EditOperationParams::new(&w, "Pocket1", p).expect("params"));
    h.execute(&w, GenerateOperation::new(&w, "Pocket1").expect("generate"));
    w
}

fn approach(p: &mut OpParams) -> &mut camcraft_app::links::Approach {
    &mut p.links_mut().expect("a pocket has links").approach
}

#[test]
fn an_entry_feed_of_its_own_is_judged_where_the_program_posts_it() {
    let warned = |w: &World| chip_pair::warnings(w).into_iter().map(|g| g.message).collect::<Vec<_>>();
    // Inside the table: silent, whatever the entry.
    for entry in [Entry3D::Plunge, Entry3D::Helix] {
        assert_eq!(warned(&pocket_job(entry, |_| {})), Vec::<String>::new(), "{entry:?}");
    }
    // F360 (x1.50) down the helix, while the pass feed stays at 200.
    let w = pocket_job(Entry3D::Helix, |p| approach(p).ramp_feed = 360.0);
    let nc = posted_nc(&w, "ramp").expect("x1.50 posts");
    assert!(f_words(&nc).contains(&360.0), "{:?}", f_words(&nc));
    let said = warned(&w);
    assert!(said.len() == 1 && said[0].starts_with("Pocket1: ramp entry feed 360 at 1500 rpm") && said[0].contains("(x1.50)"), "{said:?}");
    // The same number with a plunge entry is not posted: nothing to judge.
    let w = pocket_job(Entry3D::Plunge, |p| approach(p).ramp_feed = 360.0);
    let nc = posted_nc(&w, "unread").expect("posts");
    assert!(!f_words(&nc).contains(&360.0), "{:?}", f_words(&nc));
    assert_eq!(warned(&w), Vec::<String>::new());
    // A plunge at F360, and one over twice the table.
    let w = pocket_job(Entry3D::Plunge, |p| *plunge_mut(p) = 360.0);
    assert!(f_words(&posted_nc(&w, "plunge").expect("x1.50 posts")).contains(&360.0));
    assert!(warned(&w).iter().any(|m| m.starts_with("Pocket1: plunge feed 360 at 1500 rpm")), "{:?}", warned(&w));
    let w = pocket_job(Entry3D::Plunge, |p| *plunge_mut(p) = 600.0);
    let said = posted_nc(&w, "plunge2").expect_err("x2.50 is refused");
    assert!(said.contains("Pocket1: plunge feed 600 at 1500 rpm") && said.contains("(x2.50)"), "{said}");
    // An entry plunge feed of its own, beside a slow plunge feed.
    let w = pocket_job(Entry3D::Plunge, |p| approach(p).plunge_feed = 360.0);
    assert!(f_words(&posted_nc(&w, "own").expect("x1.50 posts")).contains(&360.0));
    assert!(warned(&w).iter().any(|m| m.starts_with("Pocket1: entry plunge feed 360 at 1500 rpm")), "{:?}", warned(&w));
}

#[test]
fn a_pass_feed_raised_for_a_thin_chip_is_judged_at_full_width_down_the_helix() {
    // Load 5% of D: the pass may run at 0.04 / 0.436 mm/tooth; the helix cuts at the full width.
    // (Judged from the parameters: an operation with no path yet counts every feed.)
    let tool = Tool { cutting: vec![STEEL_ROW], tool_material: Some(ToolMaterial::Carbide), ..catalog_tool("EM-0600-4FL") };
    let (w, mut h) = doc_with("EM", tool.clone(), "2D Adaptive", "Op1");
    h.execute(&w, SetStockMaterial::new(&w, Some(WorkMaterial::MildSteel)).expect("steel stock"));
    let judge = |ramp: f64, lead_pct: f64| {
        let mut op = op_of(&w, "Op1");
        let OpParams::Adaptive2D { feed, plunge_feed, optimal_load, .. } = &mut op.params else { panic!("not adaptive") };
        (*feed, *plunge_feed, *optimal_load) = (400.0, 60.0, 0.05);
        (approach(&mut op.params).ramp_feed, approach(&mut op.params).lead_feed_pct) = (ramp, lead_pct);
        chip_pair::problem(&w, "Op1", &op, &tool, 1500.0)
    };
    let said = judge(0.0, 100.0).expect("the helix runs at the pass feed");
    assert!(said.starts_with("Op1: ramp entry feed 400 at 1500 rpm") && said.contains("(x1.67)"), "{said}");
    let said = judge(200.0, 100.0).expect("the cut out of the helix too");
    assert!(said.starts_with("Op1: lead-in feed 400 at 1500 rpm"), "{said}");
    assert_eq!(judge(200.0, 50.0), None, "stated entry feeds clear it: the thin pass itself is inside the table");
}
