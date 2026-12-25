//! Shared fixtures and post helpers of the Brother HS wire post suites
//! (`brother_hs_wire_post`, `brother_hs_wire_post_options`, #7518, #7600).
//! Not a suite itself.
//! Provenance: our own fixtures over the shipped `brother-hs-wire.cps`
//! post and `brother-hs70a.mch` machine file.

#![allow(dead_code)]

use flecs_ecs::prelude::World;

use camcraft_app::commands::{
    CreateOperation, EditOperationParams, GenerateOperation, History, ImportModel, LoadMachine,
};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::machine::parse_mch;
use camcraft_app::operation::{
    self, AfterOperation, Height, OpParams, SrcRef, WireContourOp, WireSide, WireSkim,
};
use camcraft_app::post::{self, cnc};
use camcraft_app::posting;
use camcraft_app::world::new_world;

pub const BROTHER: &str = "Brother HS Wire EDM";
pub const MACHINE: &str = "Brother HS-70A";

pub fn cps() -> &'static str {
    posting::builtin_post_text(BROTHER).expect("registered")
}

pub fn machine_text() -> &'static str {
    posting::builtin_machine_text(MACHINE).expect("the machine file is in the library")
}

/// The CCW outline `pts` around `(cx, cy)` extruded from z = 0 to 12.
pub fn prism(cx: f64, cy: f64, pts: &[(f64, f64)]) -> Mesh {
    let p = |(x, y): (f64, f64), z: f64| Point3::new(cx + x, cy + y, z);
    let mut f = Vec::new();
    for i in 0..pts.len() {
        let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
        f.push(Triangle::new(p((0.0, 0.0), 12.0), p(a, 12.0), p(b, 12.0)));
        f.push(Triangle::new(p((0.0, 0.0), 0.0), p(b, 0.0), p(a, 0.0)));
        f.push(Triangle::new(p(a, 0.0), p(b, 0.0), p(b, 12.0)));
        f.push(Triangle::new(p(a, 0.0), p(b, 12.0), p(a, 12.0)));
    }
    Mesh::from_facets(f)
}

/// A sharp 20 x 20 square slug (the first test part of the doc).
pub fn square() -> Mesh {
    prism(0.0, 0.0, &[(10.0, 10.0), (-10.0, 10.0), (-10.0, -10.0), (10.0, -10.0)])
}

/// A 20 x 12 die opening with 2 mm corners (3-degree facets) around
/// `(cx, cy)` - a die cannot cut a sharp inside corner.
pub fn opening(cx: f64, cy: f64) -> Mesh {
    let (r, hx, hy) = (2.0, 8.0, 4.0);
    let mut pts = Vec::new();
    for (ox, oy, a0) in [(hx, hy, 0.0_f64), (-hx, hy, 90.0), (-hx, -hy, 180.0), (hx, -hy, 270.0)] {
        for s in 0..=30 {
            let t = (a0 + 3.0 * f64::from(s)).to_radians();
            pts.push((ox + r * t.cos(), oy + r * t.sin()));
        }
    }
    prism(cx, cy, &pts)
}

pub struct Cut {
    pub name: &'static str,
    pub model: &'static str,
    pub side: WireSide,
    pub start: (f64, f64),
    pub lead_arc: Option<f64>,
    pub skims: Vec<WireSkim>,
    pub after: AfterOperation,
}

pub fn cut(name: &'static str, model: &'static str, side: WireSide, start: (f64, f64)) -> Cut {
    Cut { name, model, side, start, lead_arc: None, skims: Vec::new(), after: AfterOperation::None }
}

/// The shipped HS-70A mounted, the models imported, each cut created and
/// generated on example condition 1.
pub fn doc(models: Vec<(&'static str, Mesh)>, cuts: Vec<Cut>) -> World {
    let world = new_world();
    let mut h = History::default();
    let m = parse_mch(machine_text()).expect("the machine file parses");
    h.execute(&world, LoadMachine::new(&world, "brother-hs70a.mch".into(), Some(m)).expect("mount"));
    h.execute(
        &world,
        camcraft_app::commands::AddTool::new(&world, "EDM-W025", camcraft_app::wire_tools::wire_tool(0.25))
            .expect("wire"),
    );
    for (name, mesh) in models {
        h.execute(&world, ImportModel::from_mesh(name, mesh));
    }
    for c in cuts {
        let op = WireContourOp {
            overlap: 0.0,
            lead_arc_radius: c.lead_arc,
            compensation: Default::default(),
            top_z: Height::fixed(12.0),
            bottom_z: Height::fixed(0.0),
            condition: "1".into(),
            side: c.side,
            picks: camcraft_app::path_picks::PathPicks {
                start: vec![camcraft_app::path_picks::PathPick::xy(camcraft_app::geo2d::Point2::new(c.start.0, c.start.1))],
                exit: Vec::new(), tabs: Vec::new(),
            },
            tabs: None,
            capture: true,
            both_pieces_restrained: false,
            stock_centered_in_xy_travel: false,
            taper_deg: 0.0,
            four_axis: None,
            burnout: None,
            clearance: operation::DEFAULT_CLEARANCE,
            skims: c.skims,
            sharp_corners: false,
        };
        let made = CreateOperation::new(&world, c.name, "EDM-W025", SrcRef::Entity(c.model.into()), OpParams::WireContour(op))
            .expect("op");
        h.execute(&world, made);
        if !matches!(c.after, AfterOperation::None) {
            h.execute(&world, EditOperationParams::with_after(&world, c.name, c.after).expect("after operation"));
        }
        h.execute(&world, GenerateOperation::new(&world, c.name).expect("generates"));
    }
    world
}

pub fn punch_doc() -> World {
    doc(vec![("square", square())], vec![cut("Punch1", "square", WireSide::Punch, (-20.0, 0.0))])
}

pub fn lines(text: &str) -> Vec<&str> {
    text.lines().collect()
}

pub fn count(text: &str, w: &str) -> usize {
    text.lines().filter(|l| l.split('(').next().unwrap_or_default().split_whitespace().any(|x| x == w)).count()
}

pub fn records() -> Vec<cnc::Record> {
    posting::stream_records(&punch_doc()).expect("the wire section streams")
}

pub fn run_with(recs: &[cnc::Record], options: &serde_json::Value) -> post::engine::PostOutput {
    let m = parse_mch(machine_text()).expect("parses");
    post::engine::run_with(cps(), &post::machine::mirror(&m), &cnc::serialize(recs), options).expect("the engine runs")
}

pub fn with_param(mut recs: Vec<cnc::Record>, name: &str, value: serde_json::Value) -> Vec<cnc::Record> {
    let at = recs
        .iter()
        .position(|r| matches!(r, cnc::Record::Param { name, .. } if name == "EdmCondition"))
        .expect("the stream states its EDM condition");
    recs.insert(at + 1, cnc::Record::Param { name: name.into(), value });
    recs
}

pub fn cuts(program: &str) -> usize {
    program.lines().filter(|l| ["G1 ", "G2 ", "G3 "].iter().any(|g| l.starts_with(g))).count()
}
