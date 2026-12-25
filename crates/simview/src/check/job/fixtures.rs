//! The workholding of a sim job in the program's frame (#2588), judged by the fixture laws:
//! the box of each solid first, then its closed mesh, which can only acquit a box hit. A
//! mesh that is not closed stays its box. A list that the job does not give as complete is
//! not judged, and a hit on a listed solid still fails.
//! Provenance: the laws and the mesh reading of `camcraft_sim::verify` and
//! `camcraft_sim::fixture_mesh`; the frame shift is ours.

use camcraft_sim::cl::Toolpath;
use camcraft_sim::fixture::FixtureBox;
use camcraft_sim::fixture_mesh::MeshedFixture;
use camcraft_sim::geometry::{Point3, Triangle};
use camcraft_sim::sim_bundle::{FixtureStatus, SimBundle};
use camcraft_sim::tools::ToolGeom;
use camcraft_sim::verify::{bands_vs_fixtures_held, mesh_refined, rapids_vs_fixtures_held, steel_stack, MeshSteel, Workholding};
use camcraft_sim::HolderStack;

use super::super::fixtures::walk;
use super::super::program::Program;
use super::super::report::Report;
use super::Job;

const CHECK: &str = "fixture law";
/// The chord tolerance of an arc, the one of the `--fixture` laws.
const CHORD: f64 = 0.01;

/// The boxes and closed meshes of the job's workholding in the program's frame, and why its
/// list cannot be taken as whole.
pub(super) fn place(bundle: &SimBundle, origin: [f64; 3]) -> (Vec<FixtureBox>, Vec<MeshedFixture>, Vec<String>) {
    let at = |p: Point3| Point3::new(p.x - origin[0], p.y - origin[1], p.z - origin[2]);
    let (mut boxes, mut meshes) = (Vec::new(), Vec::new());
    for f in &bundle.workholding {
        let aabb = FixtureBox { min: at(f.aabb.min), max: at(f.aabb.max) };
        boxes.push(aabb);
        if f.is_closed_mesh() {
            let tris: Vec<Triangle> = f.triangles.iter().map(|t| Triangle::new(at(t.a), at(t.b), at(t.c))).collect();
            meshes.push(MeshedFixture::new(f.file.clone(), aabb, tris.into()));
        }
    }
    let p = &bundle.provenance;
    let mut gaps = Vec::new();
    if bundle.workholding.is_empty() {
        gaps.push("the job lists no workholding, so nothing says that the work area is clear".to_owned());
    } else if p.fixture_status != FixtureStatus::Complete {
        let status = if p.fixture_status == FixtureStatus::Partial { "partial" } else { "not complete" };
        gaps.push(format!("the job's fixture_status is {status}"));
    }
    if !p.unlisted_workholding_files.is_empty() {
        gaps.push(format!("the job does not list the workholding files {}", p.unlisted_workholding_files.join(", ")));
    }
    if !p.failures.is_empty() {
        gaps.push(format!("the job records {} export failures", p.failures.len()));
    }
    if !p.gaps.is_empty() {
        gaps.push(format!("the job records the gaps: {}", p.gaps.join("; ")));
    }
    (boxes, meshes, gaps)
}

/// Judge each section against the job's workholding.
pub(super) fn check(job: &Job, program: &Program, report: &mut Report) {
    for gap in &job.gaps {
        report.not_judged(CHECK, gap);
    }
    if job.boxes.is_empty() {
        return;
    }
    let unstated = |t: Option<u32>| match t {
        Some(n) => format!("T{n}: {}", job.shapes.unstated.get(&n).map_or("the job states no holder", String::as_str)),
        None => "no tool is loaded".to_owned(),
    };
    let mut laws = |path: &Toolpath, g: &ToolGeom, n: u32| {
        let holder = match job.shapes.holder.get(&n) {
            Some(bands) => {
                let top = bands.last().map_or(g.flute_len + g.shank_len, |b| b.above + b.len);
                HolderStack { bands: bands.clone(), top, neck: Vec::new() }
            }
            None => HolderStack::cylinder(g),
        };
        let stack = steel_stack(g, &holder, None);
        let steel = MeshSteel { fixtures: &job.meshes, stack: &stack, chord_tol: CHORD };
        let wh = Workholding { a_turn_short: false, turning: &job.boxes, fixed: &[], axis: None, chain: None };
        let mut hits = mesh_refined(path, &wh, &steel, false, |w| bands_vs_fixtures_held(path, g, &holder, w.turning, None, CHORD));
        hits.extend(mesh_refined(path, &wh, &steel, true, |w| rapids_vs_fixtures_held(path, g, &holder, w.turning, None)));
        hits
    };
    let (judged, found) = walk(program, &job.tools, &unstated, "the job's workholding", &mut laws, report);
    if judged == 0 {
        report.not_judged(CHECK, "no move of the program was judged");
    } else if found == 0 && job.gaps.is_empty() {
        report.pass(CHECK, &format!("{judged} moves clear of {} workholding solids of the job", job.boxes.len()));
    }
}
