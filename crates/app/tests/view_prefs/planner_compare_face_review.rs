//! #4885: five jobs that a first version of the V2 Face cut wrong, each as a job in numbers (a diameter edited
//! under the swept outline, a deep bite with a short flute, steel inside the stock rectangle, a bar that shows a
//! rectangle, a Cut Z under the stock bottom). V2 must refuse each by name, or plan it clean by the independent
//! measure (real tool assembly, real stock, steel boxes). A job that V2 plans and the measure faults is a fault.
//! Provenance: our own tests, specced from the failures of a first version.

use super::cases::with_jaw;
use super::{Cutter, Fix, Planned, measure, under};

const EM6: Cutter = Cutter::Mill("EM-0600-4FL");
const EM8: Cutter = Cutter::Mill("EM-0800-4FL");

/// V2 refuses `f` by name, or plans it and the measure (with the `jaws`) is clean. Returns the line for the log.
fn refused_or_clean(label: &str, f: &Fix, planned: Planned, jaws: Vec<[f64; 6]>) -> String {
    match planned {
        Planned::Refused(why) => format!("{label}: refused: {why}"),
        Planned::Path(p) => {
            let job = measure::Job { jaws, ..f.measure_job() };
            let r = measure::measure(&p.moves, &job);
            assert!(r.ok(&job), "{label}: V2 planned it and the measure is red: {}", r.line(&job));
            format!("{label}: planned, clean")
        }
    }
}

#[test]
fn b1_an_edited_indexable_diameter_is_not_proved_with_the_smaller_disc() {
    let f = Fix { cut: Some(5.0), clear: Some(20.0), step: Some(24.0), one_level: true, diameter: Some(50.0), ..Fix::new(80.0, 47.0, 10.0, Cutter::FaceMill) };
    eprintln!("{}", refused_or_clean("B1", &f, under(&f, true), Vec::new()));
}

#[test]
fn b2_the_stock_is_an_obstacle_for_the_shank_and_the_holder() {
    let f = Fix { cut: Some(10.0), clear: Some(80.0), step: Some(3.0), one_level: true, ..Fix::new(40.0, 40.0, 70.0, EM6) };
    eprintln!("{}", refused_or_clean("B2", &f, under(&f, true), Vec::new()));
}

#[test]
fn b3_a_round_bar_lying_down_is_not_box_stock() {
    let f = Fix { round: true, lying: true, cut: Some(39.0), clear: Some(60.0), step: Some(3.0), top: Some(40.0), stepdown: Some(0.5), ..Fix::new(40.0, 40.0, 40.0, EM6) };
    let Planned::Refused(why) = under(&f, true) else { panic!("B3: V2 planned a round bar as a box") };
    eprintln!("B3: refused: {why}");
}

#[test]
fn b4_steel_inside_the_stock_rectangle_is_judged() {
    let f = Fix { part_top: Some(20.0), ..Fix::new(40.0, 40.0, 22.0, EM6) };
    let jaw = [-4.0, -19.0, 22.0, 4.0, -15.0, 28.0];
    let (planned, _) = with_jaw(&f, [jaw[0], jaw[1], jaw[2]], [jaw[3], jaw[4], jaw[5]], true);
    eprintln!("{}", refused_or_clean("B4", &f, planned, vec![jaw]));
}

#[test]
fn b5_a_cut_under_the_stock_bottom_is_refused() {
    let f = Fix { cut: Some(-1.0), clear: Some(12.0), step: Some(4.0), one_level: true, ..Fix::new(80.0, 50.0, 2.0, EM8) };
    let Planned::Refused(why) = under(&f, true) else { panic!("B5: V2 planned a cut under the stock bottom") };
    eprintln!("B5: refused: {why}");
}

/// The jobs of B1, B2, B4 and B5 on the OLD planner, through generation, the warnings, the gate (the collision check
/// of the simulation) and the post. The words go to the log.
#[test]
fn the_old_planner_reads_the_five_jobs_through_the_whole_road() {
    use camcraft_app::commands::{GenerateOperation, ImportModel, TagFixture};
    use camcraft_app::geometry::{Point3, cube};
    use camcraft_app::operation::planner_choice::set_planner_choice;
    use camcraft_app::posting;
    type Clamp = ([f64; 3], [f64; 3]);
    type Probe = (&'static str, Fix, Option<Clamp>);
    let jobs: Vec<Probe> = vec![
        ("B1", Fix { cut: Some(5.0), clear: Some(20.0), step: Some(24.0), one_level: true, diameter: Some(50.0), ..Fix::new(80.0, 47.0, 10.0, Cutter::FaceMill) }, None),
        ("B2", Fix { cut: Some(10.0), clear: Some(80.0), step: Some(3.0), one_level: true, ..Fix::new(40.0, 40.0, 70.0, EM6) }, None),
        ("B4", Fix { part_top: Some(20.0), ..Fix::new(40.0, 40.0, 22.0, EM6) }, Some(([-4.0, -19.0, 22.0], [4.0, -15.0, 28.0]))),
        ("B5", Fix { cut: Some(-1.0), clear: Some(12.0), step: Some(4.0), one_level: true, ..Fix::new(80.0, 50.0, 2.0, EM8) }, None),
    ];
    for (label, f, clamp) in jobs {
        let (world, mut h) = super::world_of(&f);
        if let Some((lo, hi)) = clamp {
            h.execute(&world, ImportModel::from_mesh("clamp", cube(Point3::new(lo[0], lo[1], lo[2]), Point3::new(hi[0], hi[1], hi[2]))));
            h.execute(&world, TagFixture::new(&world, "clamp", None).expect("tag"));
        }
        set_planner_choice(&world, false);
        let said = match GenerateOperation::new(&world, super::OP) {
            Err(e) => format!("REFUSED at generation: {e}"),
            Ok(cmd) => {
                h.execute(&world, cmd);
                let e = camcraft_app::model::find_by_name(&world, super::OP).expect("op");
                let tp = camcraft_app::model::toolpath_of(&world, &e).expect("path");
                let gate = posting::verification_gate(&world);
                let out = std::env::temp_dir().join(format!("camcraft-4885-inh-{label}-{}.nc", std::process::id()));
                let post = posting::post_setup(&world, &out).map(|_| "POSTED".to_string()).unwrap_or_else(|e| format!("post refused: {e}"));
                // B2 and B4 are stopped by the shared tail. B1 and B5 are posted in silence TODAY (#8826, #8825): this
                // pins that reading, and goes red when the old planner is fixed (then it pins the refusal instead).
                let silent = tp.warnings.is_empty() && gate.is_empty() && post == "POSTED";
                assert_eq!(silent, matches!(label, "B1" | "B5"), "{label}: the old planner on the whole road: {post}");
                assert!(label == "B1" || label == "B5" || post.starts_with("post refused"), "{label}: {post}");
                let _ = std::fs::remove_file(&out);
                let line = measure::measure(&camcraft_app::model::toolpath_of(&world, &e).expect("path").path.moves, &f.measure_job());
                eprintln!("INHERITED-MEASURE {label} | {}", line.line(&f.measure_job()));
                format!("generated; {} warnings (first {:?}); gate {} lines (first {:?}); {}", tp.warnings.len(), tp.warnings.first(), gate.len(), gate.first(), &post[..post.len().min(200)])
            }
        };
        eprintln!("INHERITED {label} | {said}");
    }
}
