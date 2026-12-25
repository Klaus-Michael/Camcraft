//! #4885: Face under both planners. One job of a box stock, generated on v1
//! and on v2, each path read by the independent measure of
//! `motion/tests/kernel_laws/face_measure.rs` (built from the emitted moves
//! and the stock only). The four jobs of the plan: the recorded 80 x 50
//! job, the thin 48.1 wide job, the default Face of the window and the
//! 50 mm face mill. The matrix and the refusals are in
//! `planner_compare_face_cases.rs`.
//! Provenance: our own tests, specced from the plan of the issue.

use camcraft_app::cl::Toolpath;
use camcraft_app::commands::{AddTool, CreateIndexableMill, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::component_library::builtins;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::model;
use camcraft_app::operation::planner_choice::{planner_env_override, set_planner_choice};
use camcraft_app::operation::{self, Height, OpParams, OpType, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

pub(super) use super::super::{OP, Planned, cached};
#[path = "planner_compare_face_cases.rs"] mod cases;
#[path = "planner_compare_face_review.rs"] mod review;

#[path = "../../../motion/tests/kernel_laws/face_measure.rs"]
pub(super) mod measure;

pub(super) const FACE_MILL: [&str; 2] = ["builtin:body:face-mill-50-se1204", "builtin:insert:SEHT120408"];

/// The cutter of a job: a catalog end mill, or the built-in 45 degree face mill.
#[derive(Clone, Copy, Debug)]
pub(super) enum Cutter {
    Mill(&'static str),
    FaceMill,
}

/// One Face job: the box (or round) stock about the origin in X and Y, Z from 0 to `dz`, the cutter, an optional
/// part under the face, and the edits of the seeded Face.
#[derive(Clone, Debug)]
pub(super) struct Fix {
    pub dx: f64,
    pub dy: f64,
    pub dz: f64,
    pub cutter: Cutter,
    pub part_top: Option<f64>,
    pub round: bool,
    /// A round bar lying along X (its axis horizontal), centred on Z = dz / 2.
    pub lying: bool,
    /// An edit of the tool diameter after the tool is made (a legal edit of an indexable body).
    pub diameter: Option<f64>,
    pub model_src: bool,
    pub cut: Option<f64>,
    pub clear: Option<f64>,
    pub step: Option<f64>,
    pub top: Option<f64>,
    pub stepdown: Option<f64>,
    pub one_level: bool,
    pub feeds: Option<(f64, f64)>,
    pub climb: bool,
    pub floor_stock: f64,
    pub blend: bool,
    pub air: bool,
}

impl Fix {
    pub(super) fn new(dx: f64, dy: f64, dz: f64, cutter: Cutter) -> Self {
        Self {
            dx, dy, dz, cutter, part_top: None, round: false, lying: false, diameter: None, model_src: false, cut: None, clear: None, step: None, top: None, stepdown: None,
            one_level: false, feeds: None, climb: true, floor_stock: 0.0, blend: false, air: false,
        }
    }

    fn edit(&self, p: &mut OpParams) {
        let OpParams::Face { stepover, cut_z, clearance_z, top_z, stepdown, climb, floor_stock, blend_turns, holes, feed, plunge_feed, .. } = p else {
            return;
        };
        (*climb, *floor_stock, *blend_turns) = (self.climb, self.floor_stock, self.blend);
        if self.air {
            *holes = camcraft_app::machining2d::FaceHoles::CutAir;
        }
        if let Some(c) = self.cut {
            *cut_z = Height::fixed(c);
        }
        if let Some(c) = self.clear {
            *clearance_z = Height::fixed(c);
        }
        if let Some(s) = self.step {
            *stepover = s;
        }
        if self.one_level {
            (*top_z, *stepdown) = (None, None);
        }
        if let Some(t) = self.top {
            *top_z = Some(Height::fixed(t));
        }
        if let Some(s) = self.stepdown {
            *stepdown = Some(s);
        }
        if let Some((f, pf)) = self.feeds {
            (*feed, *plunge_feed) = (f, pf);
        }
    }

    /// The Cut Z that the path must reach: Cut Z with the floor allowance, or the part top of the window default.
    pub(super) fn floor(&self) -> f64 {
        self.cut.or(self.part_top).unwrap_or(self.dz) + self.floor_stock
    }

    /// The tool of the job as the app has it: its facts (flute, shank, holder) are the real ones.
    pub(super) fn tool(&self) -> camcraft_app::tools::Tool {
        let (w, _) = world_of(self);
        let name = match self.cutter {
            Cutter::Mill(n) => n,
            Cutter::FaceMill => "T",
        };
        model::tool_of(&w, &model::find_by_name(&w, name).expect("tool entity")).expect("tool")
    }

    /// The measure's view of the job: the stock, its top, the face, the cutter's flat and full radius, the real
    /// assembly bands (flute, shank, holder), the steps and the rates.
    pub(super) fn measure_job(&self) -> measure::Job {
        let t = self.tool();
        let full = t.indexable.as_ref().map_or(t.diameter, |f| f.max_diameter.max(t.diameter));
        let seeded = self.step.is_none();
        let (feed, plunge) = self.feeds.unwrap_or((t.feed, 0.0));
        measure::Job {
            stock: [-self.dx / 2.0, -self.dy / 2.0, self.dx / 2.0, self.dy / 2.0],
            top: self.dz,
            floor: self.floor(),
            flat_r: t.face_width() / 2.0,
            cut_r: full / 2.0,
            step: self.stepdown.or(seeded.then_some(operation::FACING_STEPDOWN)),
            stepover: self.step.or(seeded.then_some(t.face_width().min(3.0))),
            bands: measure::assembly(full / 2.0, t.flute_len, t.shank_d / 2.0, t.shank_len, t.holder_d / 2.0, t.holder_len),
            bottom: Some(0.0),
            feed: self.feeds.map(|_| feed),
            plunge_feed: self.feeds.map(|_| plunge),
            clearance: Some(self.clear.unwrap_or(self.dz + 25.0)),
            jaws: Vec::new(),
        }
    }
}

/// The seeded Face on the tool, then the job's edit.
pub(super) fn params(world: &World, tool: &str, f: &Fix) -> OpParams {
    let mut p = operation::seed_params(OpType::Face.ordinal());
    let e = model::find_by_name(world, tool).expect("tool entity");
    operation::seed_for_tool(world, &mut p, &model::tool_of(world, &e).expect("tool"));
    f.edit(&mut p);
    p
}

pub(super) fn world_of(f: &Fix) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let shape = if f.round { StockShape::Cylinder { diameter: f.dx, height: f.dz } } else { StockShape::Box { dx: f.dx, dy: f.dy, dz: f.dz } };
    let at = if f.lying { Location { pos: Point3::new(-f.dx / 2.0, 0.0, f.dz / 2.0), rot: camcraft_app::geometry::quat_mul(camcraft_app::geometry::quat_from_euler(0.0, std::f64::consts::FRAC_PI_2, 0.0), camcraft_app::geometry::quat_from_axis_angle(2, 5.625_f64.to_radians())) } } else { Location::default() };
    h.execute(&world, SetStock::new(&world, shape, at).expect("stock"));
    if let Some(top) = f.part_top {
        let half = (f.dx.min(f.dy) / 2.0 - 5.0).max(1.0);
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-half, -half, 0.0), Point3::new(half, half, top))));
    }
    let tool = match f.cutter {
        Cutter::Mill(name) => {
            let (_, t) = catalog().into_iter().find(|(n, _)| *n == name).expect("catalog");
            h.execute(&world, AddTool::new(&world, name, t).expect("tool"));
            name
        }
        Cutter::FaceMill => {
            let part = |id: &str| builtins().into_iter().find(|c| c.component.id() == id).expect("built-in component");
            h.execute(&world, CreateIndexableMill::new(&world, "T", &part(FACE_MILL[0]), Some(&part(FACE_MILL[1])), 4, &[]).expect("mill"));
            if let Some(d) = f.diameter {
                let e = model::find_by_name(&world, "T").expect("tool entity");
                let t = model::tool_of(&world, &e).expect("tool");
                h.execute(&world, camcraft_app::commands::ChangeTool::new(&world, "T", camcraft_app::tools::Tool { diameter: d, ..t }).expect("a legal edit of the diameter"));
            }
            "T"
        }
    };
    let src = if f.model_src { SrcRef::Entity("part".into()) } else { SrcRef::Stock };
    let p = params(&world, tool, f);
    h.execute(&world, CreateOperation::new(&world, OP, tool, src, p).expect("create the Face"));
    (world, h)
}

/// The Face of `f` generated under one Settings choice: its path, or the refusal text.
pub(super) fn under(f: &Fix, v2: bool) -> Planned {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let (world, mut h) = world_of(f);
    set_planner_choice(&world, v2);
    match GenerateOperation::new(&world, OP) {
        Ok(cmd) => {
            h.execute(&world, cmd);
            Planned::Path(Box::new(cached(&world).expect("a generated op has its path")))
        }
        Err(e) => {
            assert!(cached(&world).is_none(), "a refusal leaves no toolpath");
            Planned::Refused(e.to_string())
        }
    }
}

pub(super) fn path_of(p: Planned, what: &str) -> Toolpath {
    match p {
        Planned::Path(t) => *t,
        Planned::Refused(why) => panic!("{what}: refused: {why}"),
    }
}

/// The four jobs of the plan.
pub(super) fn jobs() -> [(&'static str, Fix); 4] {
    let mill = Cutter::Mill("EM-0800-4FL");
    let recorded = Fix { cut: Some(9.0), clear: Some(20.0), step: Some(4.0), one_level: true, feeds: Some((1000.0, 300.0)), ..Fix::new(80.0, 50.0, 10.0, mill) };
    let face_mill = Fix { cut: Some(16.0), clear: Some(30.0), step: Some(40.0), top: Some(20.0), stepdown: Some(4.0), ..Fix::new(200.0, 160.0, 20.0, Cutter::FaceMill) };
    [
        ("recorded 80 x 50, 8 mm, step 4", recorded.clone()),
        ("thin 80 x 48.1, 8 mm, step 4", Fix { dy: 48.1, ..recorded }),
        ("window default 40 x 40, 6 mm, part top 20, stock 22", Fix { part_top: Some(20.0), ..Fix::new(40.0, 40.0, 22.0, Cutter::Mill("EM-0600-4FL")) }),
        ("face mill 200 x 160, 50 mm 45 deg, step 40, one level of 4", face_mill),
    ]
}

/// Step 1 and 2 of the plan: each job on both planners, read by the measure. The numbers go to the log.
#[test]
fn the_four_jobs_on_both_planners_read_by_the_independent_measure() {
    for (name, fix) in jobs() {
        let job = fix.measure_job();
        let old = path_of(under(&fix, false), &format!("{name}: v1"));
        let r1 = measure::measure(&old.moves, &job);
        if name.starts_with("recorded") {
            eprintln!("PATHDUMP v1 {}", old.moves.iter().map(|m| format!("{}:{:.3},{:.3},{:.3},{:.3},{:.3}", if m.kind == camcraft_app::cl::MoveKind::Rapid { 'R' } else { 'F' }, m.from.x, m.from.y, m.to.x, m.to.y, m.to.z)).collect::<Vec<_>>().join(";"));
        }
        eprintln!("BASELINE v1 | {name} | {}", r1.line(&job));
        assert!(r1.left_area.iter().all(|a| *a < 0.01) && r1.min_tip >= job.floor - 1e-6 && r1.rapid_in_stock == 0, "{name}: v1 {}", r1.line(&job));
        let (w1, w2) = (cached_warnings(&fix, false), cached_warnings(&fix, true));
        eprintln!("WARNINGS {name} | v1 {w1:?} | v2 {w2:?}");
        assert!(w2.is_empty(), "{name}: the shared gouge law is silent on V2: {w2:?}");
        let new = path_of(under(&fix, true), &format!("{name}: v2"));
        if name.starts_with("recorded") {
            eprintln!("PATHDUMP v2 {}", new.moves.iter().map(|m| format!("{}:{:.3},{:.3},{:.3},{:.3},{:.3}", if m.kind == camcraft_app::cl::MoveKind::Rapid { 'R' } else { 'F' }, m.from.x, m.from.y, m.to.x, m.to.y, m.to.z)).collect::<Vec<_>>().join(";"));
        }
        let r2 = measure::measure(&new.moves, &job);
        eprintln!("V2 | {name} | {}", r2.line(&job));
        assert!(r2.ok(&job), "{name}: v2 {}", r2.line(&job));
    }
}

/// The warnings of the cached path of the job under one planner.
fn cached_warnings(f: &Fix, v2: bool) -> Vec<String> {
    let (world, mut h) = world_of(f);
    set_planner_choice(&world, v2);
    h.execute(&world, GenerateOperation::new(&world, OP).expect("generates"));
    let e = model::find_by_name(&world, OP).expect("op");
    model::toolpath_of(&world, &e).expect("path").warnings.iter().map(|w| format!("{w:?}")).collect()
}
