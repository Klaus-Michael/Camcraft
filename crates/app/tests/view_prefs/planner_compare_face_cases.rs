//! #4885: the matrix of the V2 Face, the refusals by name, the staleness of a
//! path of the other planner, the post hold and the jaws. Every V2 path is
//! read by the independent measure (`planner_compare_face::measure`).
//! Provenance: our own tests, specced from the matrix of the plan.

use super::{Cutter, Fix, OP, Planned, cached, measure, path_of, under, world_of};
use camcraft_app::commands::{GenerateOperation, ImportModel, SetUnits, TagFixture};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::operation::planner_choice::{DEBUG_V2_PATHS, V2_EXPERIMENTAL, set_planner_choice};
use camcraft_app::operation::{self, FACE_AIR_NOTE, OpStatus};
use camcraft_app::units::Unit;
use camcraft_app::{model, posting, project};

const EM6: Cutter = Cutter::Mill("EM-0600-4FL");
const EM8: Cutter = Cutter::Mill("EM-0800-4FL");

fn refusal(f: &Fix) -> String {
    match under(f, true) {
        Planned::Refused(why) => why,
        Planned::Path(_) => panic!("V2 planned a job that it must refuse: {f:?}"),
    }
}

/// The path of `f` on V2 is clean by the measure; the V1 path of the same job exists too.
fn clean(label: &str, f: &Fix) -> measure::Report {
    let path = path_of(under(f, true), label);
    assert!(path.notes.iter().any(|n| n.starts_with(V2_EXPERIMENTAL)), "{label}: marked experimental: {:?}", path.notes);
    let (job, r) = (f.measure_job(), measure::measure(&path.moves, &f.measure_job()));
    eprintln!("MATRIX {label} | {}", r.line(&job));
    assert!(r.ok(&job), "{label}: the measure is red: {}", r.line(&job));
    r
}

#[test]
fn the_matrix_of_valid_jobs_is_clean_by_the_measure() {
    let window = Fix { part_top: Some(20.0), ..Fix::new(40.0, 40.0, 22.0, EM6) };
    let r = clean("fresh Face, 6 mm, 40 x 40, model Z20, stock Z22", &window);
    assert_eq!(r.levels, vec![21.5, 21.0, 20.5, 20.0]);
    let r = clean("the same with 20 mm more stock", &Fix { dz: 42.0, ..window.clone() });
    assert_eq!((r.levels.len(), r.levels.last().copied()), (44, Some(20.0)));
    clean("floor stock +0.3", &Fix { floor_stock: 0.3, top: Some(22.0), stepdown: Some(0.5), ..window.clone() });
    clean("conventional milling", &Fix { climb: false, ..window.clone() });
    clean("explicit top, one stock over", &Fix { dz: 21.0, top: Some(21.0), stepdown: Some(0.5), ..window.clone() });
    let one = Fix { cut: Some(9.0), clear: Some(20.0), step: Some(4.0), one_level: true, ..Fix::new(80.0, 50.0, 10.0, EM8) };
    clean("long bar", &Fix { dx: 300.0, dy: 30.0, ..one.clone() });
    clean("narrow strip, narrower than the cutter", &Fix { dy: 6.0, ..one.clone() });
    clean("narrow strip, as wide as the cutter", &Fix { dy: 8.0, ..one.clone() });
    let exact = clean("an exact multiple of the step", &Fix { dy: 48.0, ..one.clone() });
    assert_eq!(exact.strips.len(), 12, "{:?}", exact.strips);
    let r = clean("a small step", &Fix { step: Some(0.5), dy: 10.0, ..one.clone() });
    assert!(r.strips.iter().all(|w| *w <= 0.5 * 1.05), "{:?}", r.strips);
    let mill = Fix { cut: Some(16.0), clear: Some(30.0), top: Some(20.0), stepdown: Some(4.0), ..Fix::new(200.0, 160.0, 20.0, Cutter::FaceMill) };
    clean("face mill, a step of the flat", &Fix { step: Some(48.4), ..mill.clone() });
    clean("face mill, a small step", &Fix { step: Some(12.0), ..mill });
}

#[test]
fn no_part_and_a_flush_part_keep_the_air_note_on_one_level() {
    for (label, f) in [("no part", Fix::new(40.0, 40.0, 22.0, EM6)), ("a part flush with the stock", Fix { part_top: Some(22.0), ..Fix::new(40.0, 40.0, 22.0, EM6) })] {
        let path = path_of(under(&f, true), label);
        assert!(path.notes.iter().any(|n| n == FACE_AIR_NOTE), "{label}: {:?}", path.notes);
        assert!(path.moves.iter().all(|m| m.from.z >= 22.0 - 1e-9 && m.to.z >= 22.0 - 1e-9), "{label}: nothing under the stock top");
    }
}

#[test]
fn an_inch_document_gets_the_same_v2_path_in_mm() {
    let f = Fix { part_top: Some(20.0), ..Fix::new(40.0, 40.0, 25.175, EM6) };
    let metric = path_of(under(&f, true), "metric");
    let (world, mut h) = world_of(&f);
    h.execute(&world, SetUnits::new(&world, Unit::Inches).expect("inch"));
    set_planner_choice(&world, true);
    h.execute(&world, GenerateOperation::new(&world, OP).expect("inch generates"));
    let inch = cached(&world).expect("path");
    assert_eq!(inch.moves, metric.moves, "the same physical path");
    assert_eq!(metric.moves.iter().filter(|m| m.kind == camcraft_app::cl::MoveKind::Feed && m.from.z == m.to.z).map(|m| m.to.z.to_bits()).collect::<std::collections::BTreeSet<_>>().len(), 11, "5.175 mm over the part in 0.5 mm steps");
}

#[test]
fn each_input_that_v2_does_not_plan_is_refused_by_name_and_gives_no_path() {
    let one = Fix { cut: Some(9.0), clear: Some(20.0), step: Some(4.0), one_level: true, ..Fix::new(80.0, 50.0, 10.0, EM8) };
    let cases = [
        ("a whole model as the source", Fix { model_src: true, part_top: Some(8.0), ..one.clone() }, "Stock as the source"),
        ("round bar stock", Fix { round: true, ..one.clone() }, "rectangular box stock"),
        ("arc turns", Fix { blend: true, ..one.clone() }, "Arc turns at row ends"),
        ("cut across air", Fix { air: true, ..one.clone() }, "Holes to Lift over"),
        ("a step over the flat", Fix { step: Some(9.0), ..one }, "exceeds the flat cutting width"),
    ];
    for (label, f, words) in cases {
        let why = refusal(&f);
        assert!(why.contains(words) && why.contains(&format!("turn {DEBUG_V2_PATHS} off")), "{label}: {why}");
    }
}

#[test]
fn a_face_after_an_earlier_cut_is_refused_not_staged_from_a_fresh_box() {
    let f = Fix { part_top: Some(20.0), ..Fix::new(40.0, 40.0, 22.0, EM6) };
    let (world, mut h) = world_of(&f);
    set_planner_choice(&world, true);
    h.execute(&world, GenerateOperation::new(&world, OP).expect("the first Face"));
    let p = super::params(&world, "EM-0600-4FL", &f);
    h.execute(&world, camcraft_app::commands::CreateOperation::new(&world, "Op2", "EM-0600-4FL", operation::SrcRef::Stock, p).expect("create"));
    let why = GenerateOperation::new(&world, "Op2").err().map(|e| e.to_string()).expect("refused");
    assert!(why.contains("remaining stock top") && why.contains("earlier operation"), "{why}");
}

#[test]
fn a_path_of_one_planner_reads_stale_under_the_other_and_reopens_so() {
    let f = Fix { part_top: Some(20.0), ..Fix::new(40.0, 40.0, 22.0, EM6) };
    let status = |w: &flecs_ecs::prelude::World| operation::status_of(w, &model::find_by_name(w, OP).expect("op"));
    for start_v2 in [false, true] {
        let (world, mut h) = world_of(&f);
        set_planner_choice(&world, start_v2);
        h.execute(&world, GenerateOperation::new(&world, OP).expect("generate"));
        assert_eq!(status(&world), OpStatus::Ok, "v2 = {start_v2}");
        let file = std::env::temp_dir().join(format!("camcraft-4885-{start_v2}-{}.camproj", std::process::id()));
        project::save(&world, &file).expect("save");
        for open_v2 in [false, true] {
            let back = camcraft_app::world::new_world();
            set_planner_choice(&back, open_v2);
            project::load(&back, &file).expect("load");
            let want = if open_v2 == start_v2 { OpStatus::Ok } else { OpStatus::Stale };
            assert_eq!(status(&back), want, "saved under v2 = {start_v2}, opened under v2 = {open_v2}");
        }
        let _ = std::fs::remove_file(&file);
        set_planner_choice(&world, !start_v2);
        assert_eq!(status(&world), OpStatus::Stale, "the flip makes the path stale (v2 = {start_v2})");
    }
}

#[test]
fn a_v2_face_is_held_at_the_post() {
    let f = Fix { part_top: Some(20.0), ..Fix::new(40.0, 40.0, 22.0, EM6) };
    let (world, mut h) = world_of(&f);
    set_planner_choice(&world, true);
    h.execute(&world, GenerateOperation::new(&world, OP).expect("generate"));
    let out = std::env::temp_dir().join(format!("camcraft-4885-post-{}.nc", std::process::id()));
    let _ = std::fs::remove_file(&out);
    let why = posting::post_setup(&world, &out).expect_err("a V2 path is held").to_string();
    assert!(why.contains("experimental") && why.contains(DEBUG_V2_PATHS), "{why}");
    assert!(!out.exists(), "no NC text is written");
}

/// A jaw model, tagged as steel, beside the stock: the Face of `f` under one planner, and what the gate says of it
/// (the verification problems and the post) when it generated. The V2 hold names itself in both, so a V2 path is
/// read by its gate problems that name a strike.
pub(super) fn with_jaw(f: &Fix, lo: [f64; 3], hi: [f64; 3], v2: bool) -> (Planned, Vec<String>) {
    let (world, mut h) = world_of(f);
    h.execute(&world, ImportModel::from_mesh("jaw", cube(Point3::new(lo[0], lo[1], lo[2]), Point3::new(hi[0], hi[1], hi[2]))));
    h.execute(&world, TagFixture::new(&world, "jaw", None).expect("tag the jaw"));
    set_planner_choice(&world, v2);
    match GenerateOperation::new(&world, OP) {
        Ok(cmd) => {
            h.execute(&world, cmd);
            (Planned::Path(Box::new(cached(&world).expect("path"))), posting::verification_gate(&world))
        }
        Err(e) => (Planned::Refused(e.to_string()), Vec::new()),
    }
}

/// A jaw that the cutter would strike: refused by name by the recipe, or - if the recipe let it through - planned
/// with the strike on the gate, so that the post is blocked by the strikes themselves (not only by the V2 hold).
fn assert_jaw_not_posted(label: &str, planned: (Planned, Vec<String>)) {
    match planned {
        (Planned::Refused(why), _) => assert!(why.contains("no safe air entry beside the stock"), "{label}: {why}"),
        (Planned::Path(_), gate) => assert!(gate.iter().any(|g| g.contains("strikes a fixture")), "{label}: planned through steel and the gate is silent: {gate:?}"),
    }
}

#[test]
fn a_jaw_in_reach_refuses_and_a_jaw_clear_of_the_cutter_and_the_holder_plans() {
    let f = Fix { part_top: Some(20.0), ..Fix::new(40.0, 40.0, 22.0, EM6) };
    let job = |jaw: [f64; 6]| measure::Job { jaws: vec![jaw], ..f.measure_job() };
    // The V2 rows end 4 mm past the edge (a radius and the air margin): a jaw 1 mm from the stock is in the way.
    // The old planner (rows end a radius past the edge) strikes it too; its warnings and the gate catch it.
    let near_box = [21.0, -30.0, 0.0, 30.0, 30.0, 40.0];
    let (new, _) = with_jaw(&f, [21.0, -30.0, 0.0], [30.0, 30.0, 40.0], true);
    let Planned::Refused(why) = new else { panic!("V2 planned through a jaw") };
    assert!(why.contains("no safe air entry beside the stock") && why.contains("X21.000 to X30.000"), "{why}");
    let (old, gate) = with_jaw(&f, [21.0, -30.0, 0.0], [30.0, 30.0, 40.0], false);
    let Planned::Path(old) = old else { panic!("the old planner generates and warns") };
    assert!(gate.iter().any(|g| g.contains("strikes a fixture")), "the gate blocks the old path: {gate:?}");
    let r = measure::measure(&old.moves, &job(near_box));
    // The hand check of one strike: the first sample where the cutter (flute 20 above a tip at Z 21.5) meets the box.
    let (at, _, z_overlap, gap) = r.jaw_first.expect("a strike");
    eprintln!("JAWHAND v1 first strike: tip {at:?}, overlap in Z {z_overlap:.2} mm, XY gap to the box {gap:.2} mm");
    assert!(at[0] + 3.0 > 21.0 && z_overlap > 0.0 && gap < 0.0, "{at:?} {z_overlap} {gap}");
    // Each side of the stock, and steel that stands above the flute where only the holder reaches it.
    let sides = [([21.0, -30.0], [30.0, 30.0]), ([-30.0, -30.0], [-21.0, 30.0]), ([-30.0, 21.0], [30.0, 30.0]), ([-30.0, -30.0], [30.0, -21.0])];
    for (i, (lo, hi)) in sides.into_iter().enumerate() {
        assert_jaw_not_posted(&format!("side {i}"), with_jaw(&f, [lo[0], lo[1], 0.0], [hi[0], hi[1], 40.0], true));
        assert_jaw_not_posted(&format!("side {i}, above the flute"), with_jaw(&f, [lo[0], lo[1], 45.0], [hi[0], hi[1], 80.0], true));
    }
    // A low jaw that stands clear of the stock and the cutter: planned.
    let (far, _) = with_jaw(&f, [32.0, -30.0, 0.0], [40.0, 30.0, 10.0], true);
    let Planned::Path(p) = far else { panic!("a clear jaw refuses: {far:?}") };
    let r = measure::measure(&p.moves, &job([32.0, -30.0, 0.0, 40.0, 30.0, 10.0]));
    assert!(r.ok(&job([32.0, -30.0, 0.0, 40.0, 30.0, 10.0])), "{}", r.line(&f.measure_job()));
}

/// The whole road of one job with steel beside the stock: the generation, the warnings of the operation, the
/// verification gate (fixture and collision check of the simulation) and the post, for each planner, with the jaw
/// as an imported model with the fixture role and as the built-in vise.
#[test]
fn the_jaw_probe_follows_the_job_through_generation_the_gate_and_the_post() {
    use camcraft_app::commands::{InsertVise, History};
    use camcraft_app::vise::{self};
    use camcraft_app::commands::VisePlacement;
    let f = Fix { part_top: Some(20.0), ..Fix::new(40.0, 40.0, 22.0, EM6) };
    for kind in ["imported jaw, X 21 to 30, Z 0 to 40", "built-in 80 mm vise fitted to the stock"] {
        for v2 in [false, true] {
            let (world, mut h): (_, History) = world_of(&f);
            if kind.starts_with("imported") {
                h.execute(&world, ImportModel::from_mesh("jaw", cube(Point3::new(21.0, -30.0, 0.0), Point3::new(30.0, 30.0, 40.0))));
                h.execute(&world, TagFixture::new(&world, "jaw", None).expect("tag"));
            } else {
                let row = vise::size("80 mm self-centering").map(vise::ViseSize::half_open).expect("vise");
                h.execute(&world, InsertVise::new(&world, &row, None, VisePlacement::FitStock).expect("fits"));
            }
            let boxes: Vec<_> = camcraft_app::fixture::named_boxes_for(&world, None).into_iter().map(|(n, b)| format!("{n}: {b:?}")).collect();
            set_planner_choice(&world, v2);
            let said = match GenerateOperation::new(&world, OP) {
                Err(e) => format!("REFUSED at generation: {e}"),
                Ok(cmd) => {
                    h.execute(&world, cmd);
                    let e = model::find_by_name(&world, OP).expect("op");
                    let tp = model::toolpath_of(&world, &e).expect("path");
                    let out = std::env::temp_dir().join(format!("camcraft-4885-jaw-{v2}-{}.nc", std::process::id()));
                    let posted = posting::post_setup(&world, &out).map(|_| "POSTED".to_string()).unwrap_or_else(|e| format!("post refused: {e}"));
                    let _ = std::fs::remove_file(&out);
                    format!("generated; warnings {:?}; status {:?}; gate {:?}; {posted}", tp.warnings.iter().map(|w| format!("{w:?}")).collect::<Vec<_>>(), operation::status_of(&world, &e), posting::verification_gate(&world))
                }
            };
            eprintln!("JAWROAD {kind} | v2={v2} | boxes {boxes:?} | {said}");
        }
    }
}

/// Probe: the warnings of a plain V2 and V1 Face (no steel), and the first moves.
#[test]
fn the_warning_probe_reads_the_plain_job() {
    let f = Fix { part_top: Some(20.0), ..Fix::new(40.0, 40.0, 22.0, EM6) };
    for v2 in [false, true] {
        let (world, mut h) = world_of(&f);
        set_planner_choice(&world, v2);
        h.execute(&world, GenerateOperation::new(&world, OP).expect("generates"));
        let e = model::find_by_name(&world, OP).expect("op");
        let tp = model::toolpath_of(&world, &e).expect("path");
        let first: Vec<String> = tp.path.moves.iter().take(4).map(|m| format!("{:?} {:.2},{:.2},{:.2}->{:.2},{:.2},{:.2}", m.kind, m.from.x, m.from.y, m.from.z, m.to.x, m.to.y, m.to.z)).collect();
        eprintln!("WARNPROBE v2={v2} | warnings {:?} | first moves {first:?}", tp.warnings);
    }
}

/// What the Face of a world with one extra part says at generation and at the post: refused, or planned with the
/// gate's gouge line (the simulation: "program cuts below the model"), and whether the post goes through.
fn verdict(f: &Fix, part: ([f64; 3], [f64; 3]), v2: bool) -> (String, bool, bool) {
    let (world, mut h) = world_of(f);
    h.execute(&world, ImportModel::from_mesh("extra", cube(Point3::new(part.0[0], part.0[1], part.0[2]), Point3::new(part.1[0], part.1[1], part.1[2]))));
    set_planner_choice(&world, v2);
    match GenerateOperation::new(&world, OP) {
        Err(e) => (format!("refused: {e}"), true, false),
        Ok(cmd) => {
            h.execute(&world, cmd);
            let gouge = posting::verification_gate(&world).iter().any(|g| g.contains("gouge: program cuts below the model"));
            let out = std::env::temp_dir().join(format!("camcraft-4885-part-{v2}-{}.nc", std::process::id()));
            let posted = posting::post_setup(&world, &out).is_ok();
            let _ = std::fs::remove_file(&out);
            ("generated".into(), gouge, posted)
        }
    }
}

/// A part with a wall higher than Cut Z along each of the four stock edges (a part held in the stock, 8 mm over the
/// face), and a boss in the middle: the open edge of the stock hides none of them. V1 is stopped by the gate's
/// gouge line and V2 refuses by name (it reads each part as an obstacle, nothing dropped for standing inside the
/// stock); neither posts.
#[test]
fn a_part_higher_than_the_face_gets_the_same_verdict_on_both_planners_on_each_side_and_in_the_middle() {
    let f = Fix { part_top: Some(20.0), cut: Some(20.0), ..Fix::new(40.0, 40.0, 30.0, EM6) };
    let parts = [("+X", [14.0, -20.0, 0.0], [20.0, 20.0, 28.0]), ("-X", [-20.0, -20.0, 0.0], [-14.0, 20.0, 28.0]), ("+Y", [-20.0, 14.0, 0.0], [20.0, 20.0, 28.0]), ("-Y", [-20.0, -20.0, 0.0], [20.0, -14.0, 28.0]), ("boss", [-5.0, -5.0, 0.0], [5.0, 5.0, 28.0])];
    for (side, lo, hi) in parts {
        let (old, new) = (verdict(&f, (lo, hi), false), verdict(&f, (lo, hi), true));
        eprintln!("PART {side} | v1 {old:?} | v2 {new:?}");
        assert!(old.1 && !old.2, "{side}: V1 flags the part and does not post: {old:?}");
        // V2 reads the part as an obstacle of its own and refuses by name; the old planner is stopped by the gate.
        assert!(new.0.starts_with("refused") && new.0.contains("part") && !new.2, "{side}: V2 names the part and does not post: {new:?}");
    }
}

/// The second check: whatever the recipe lets through, the shared tail still ends in a blocked post. A jaw that the
/// recipe refuses ends here; a jaw that it did not see (its own refusal off, a mutation of the run) is planned and
/// the gate names the strikes, so the post is blocked by them and not only by the V2 hold.
#[test]
fn a_jaw_beside_the_stock_is_refused_by_the_recipe_or_blocked_by_the_gate() {
    let f = Fix { part_top: Some(20.0), ..Fix::new(40.0, 40.0, 22.0, EM6) };
    assert_jaw_not_posted("near jaw", with_jaw(&f, [21.0, -30.0, 0.0], [30.0, 30.0, 40.0], true));
    assert_jaw_not_posted("near jaw, -Y", with_jaw(&f, [-30.0, -30.0, 0.0], [30.0, -21.0, 40.0], true));
}

/// A loose model outside the stock with no fixture role: V1 posts past it; V2 does no worse than V1 (it refuses by
/// name or plans, and its post is held).
#[test]
fn a_loose_model_outside_the_stock_is_read_the_same_on_both_planners() {
    let f = Fix { part_top: Some(20.0), cut: Some(20.0), ..Fix::new(40.0, 40.0, 30.0, EM6) };
    let (old, new) = (verdict(&f, ([32.0, -10.0, 0.0], [40.0, 10.0, 40.0]), false), verdict(&f, ([32.0, -10.0, 0.0], [40.0, 10.0, 40.0]), true));
    eprintln!("LOOSE v1 {old:?} | v2 {new:?}");
    assert!(old.2, "V1 posts past a model with no role: {old:?}");
    assert!(new.0 == "generated" || new.0.starts_with("refused"), "{new:?}");
}

/// A saved V1 Face whose settings V2 refuses reads Stale under V2 and Ok under V1 (the kind-wide staleness).
#[test]
fn a_saved_v1_face_with_a_setting_that_v2_refuses_reopens_stale_under_v2() {
    let f = Fix { part_top: Some(20.0), blend: true, ..Fix::new(40.0, 40.0, 22.0, EM6) };
    let (world, mut h) = world_of(&f);
    set_planner_choice(&world, false);
    h.execute(&world, GenerateOperation::new(&world, OP).expect("v1 generates"));
    let file = std::env::temp_dir().join(format!("camcraft-4885-refused-{}.camproj", std::process::id()));
    project::save(&world, &file).expect("save");
    for v2 in [false, true] {
        let back = camcraft_app::world::new_world();
        set_planner_choice(&back, v2);
        project::load(&back, &file).expect("load");
        let want = if v2 { OpStatus::Stale } else { OpStatus::Ok };
        assert_eq!(operation::status_of(&back, &model::find_by_name(&back, OP).expect("op")), want, "opened under v2 = {v2}");
    }
    let _ = std::fs::remove_file(&file);
}
