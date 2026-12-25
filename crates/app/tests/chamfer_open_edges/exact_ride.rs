//! #6594 S3a part 2 through the operation layer: a 2D Chamfer or a Trace on
//! a reduced-fidelity model passes the program gate only when every feed is
//! proved on the exact edges of a face table that was read in this session.
//! Each other case keeps the refusal of `fidelity_refusal`, word for word.
//!
//! Gate map (#6594): covers app::operation (exact_loop, exact_ride,
//! stamp_6594, selection, stitch), app::model_fidelity (op_problem),
//! app::posting (program options, header notes), app::brep_faces (read_of),
//! geometry::level_edge.
//!
//! Provenance: our own made-up slot-shaped plate; no vendor material.

use std::f64::consts::{FRAC_PI_2, PI};
use std::sync::Arc;

use camcraft_app::commands::{AddTool, ChangeTool, CreateOperation, CreateSetup, EditOperationParams, GenerateOperation, History, ImportModel, SetOperationSetup, SetPostOptions, SetStock, SetUnits, UpdateModel};
use camcraft_geometry::face_ranges::FacetRange;
use camcraft_geometry::brep_faces::{BodyKind, BodySpan, BrepEdge, BrepFace, BrepFaces, EdgeCurve, FaceSurface};
use camcraft_app::geometry::{feature, Mesh, Point3, Triangle};
use camcraft_app::operation::{exact_ride, status_of, FeatureSel, GeoSel, Height, OpParams, OpStatus, SrcRef};
use camcraft_app::schema::{CoarseCause, PostOptions};
use camcraft_app::tools::catalog;
use camcraft_app::{brep_faces, model, model_fidelity, posting};
use flecs_ecs::prelude::World;

use super::{CONE, Side, StockShape, params};

pub(super) const R: f64 = 8.0;
pub(super) const L: f64 = 20.0;
pub(super) const H: f64 = 10.0;
/// Chords in each half circle: 0.012 mm of sagitta, over the promise.
const N: usize = 29;
const CHORD: f64 = 0.012;
/// The refusal of `main`, every word of it.
pub(super) const REFUSAL: &str = "CHM: model 'part' was imported at reduced fidelity (surfaces are approximated to within 0.012 mm) and this kind of operation cannot be verified against it; re-import with a larger STEP facet budget, or export the file again with a tighter tolerance";
/// A change of the face table.
type Edit = fn(&mut BrepFaces);

/// The outline of the plate, anticlockwise: a straight side, a half circle,
/// a straight side, a half circle; each with its corner points.
fn outline() -> [Vec<[f64; 2]>; 4] {
    let half = |cx: f64, from: f64| (0..=N).map(|i| from + PI * i as f64 / N as f64).map(|t| [cx + R * t.cos(), R * t.sin()]).collect::<Vec<_>>();
    let (right, left) = (half(L, -FRAC_PI_2), half(-L, FRAC_PI_2));
    let (Some(&a), Some(&b), Some(&c), Some(&d)) = (right.first(), right.last(), left.first(), left.last()) else { panic!("half circles have ends") };
    [vec![d, a], right, vec![b, c], left]
}

/// The plate as facets, and its exact face table: top, bottom, four sides.
pub(super) fn plate() -> (Mesh, BrepFaces) {
    let sides = outline();
    let mut facets: Vec<Triangle> = Vec::new();
    let mut ranges: Vec<FacetRange> = Vec::new();
    let p = |q: [f64; 2], z: f64| Point3::new(q[0], q[1], z);
    let mut face = |facets: &mut Vec<Triangle>, new: Vec<Triangle>| {
        let start = facets.len();
        facets.extend(new);
        ranges.push(FacetRange { start, end: facets.len(), face: u32::try_from(ranges.len()).expect("few faces") });
    };
    let rim: Vec<[f64; 2]> = sides.iter().flat_map(|s| s[..s.len() - 1].to_vec()).collect();
    let cap = |z: f64, up: bool| {
        (0..rim.len())
            .map(|i| (rim[i], rim[(i + 1) % rim.len()]))
            .map(|(a, b)| if up { Triangle::new(p([0.0, 0.0], z), p(a, z), p(b, z)) } else { Triangle::new(p([0.0, 0.0], z), p(b, z), p(a, z)) })
            .collect::<Vec<_>>()
    };
    face(&mut facets, cap(H, true));
    face(&mut facets, cap(0.0, false));
    for s in &sides {
        let wall = s.windows(2).flat_map(|w| [Triangle::new(p(w[0], 0.0), p(w[1], 0.0), p(w[1], H)), Triangle::new(p(w[0], 0.0), p(w[1], H), p(w[0], H))]).collect();
        face(&mut facets, wall);
    }
    let mut edges: Vec<BrepEdge> = Vec::new();
    for (z, cap) in [(H, 0_u32), (0.0, 1)] {
        for (i, s) in sides.iter().enumerate() {
            let (a, b) = (s[0], s[s.len() - 1]);
            let ends = [[a[0], a[1], z], [b[0], b[1], z]];
            let arc = |cx: f64, start: f64| EdgeCurve::Circle { center: [cx, 0.0, z], axis: [0.0, 0.0, 1.0], x: [1.0, 0.0, 0.0], radius: R, start, sweep: PI };
            let curve = match i {
                1 => arc(L, -FRAC_PI_2),
                3 => arc(-L, FRAC_PI_2),
                _ => EdgeCurve::Line { a: ends[0], b: ends[1] },
            };
            edges.push(BrepEdge { curve, faces: vec![cap, 2 + i as u32], seam: false, tolerance: 0.01, gap_mm: Some(0.001), ends });
        }
    }
    let faces = (0..6_u32)
        .map(|f| BrepFace { surface: FaceSurface::Other, forward: true, edges: (0..8_u32).filter(|e| edges[*e as usize].faces.contains(&f)).collect(), body: 0 })
        .collect();
    let bodies = vec![BodySpan { kind: BodyKind::Solid, facets: 0..facets.len(), faces: 0..6, edges: 0..8 }];
    (Mesh::from_facets(facets), BrepFaces { ranges, faces, edges, bodies, chord_mm: CHORD })
}

/// What a test document starts from.
pub(super) struct Doc {
    pub(super) w: World,
    pub(super) h: History,
}

/// The plate with its table changed by `edit`, imported at `chord`, in stock
/// of its own shape, with the cone.
fn doc_at(chord: Option<f64>, edit: impl Fn(&mut BrepFaces)) -> Doc {
    let (mesh, mut table) = plate();
    edit(&mut table);
    let (w, mut h) = (camcraft_app::world::new_world(), History::default());
    let cmd = ImportModel::from_mesh("part", mesh).with_fidelity(chord).with_brep_faces(Some(Arc::new(table)));
    h.execute(&w, cmd);
    h.execute(&w, SetStock::new(&w, StockShape::FromModel { source: "part".into() }, Default::default()).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == CONE).map(|(_, t)| t).expect("catalog cone");
    h.execute(&w, AddTool::new(&w, CONE, tool).expect("tool"));
    Doc { w, h }
}

pub(super) fn doc(edit: impl Fn(&mut BrepFaces)) -> Doc {
    doc_at(Some(CHORD), edit)
}

/// The rim of the plate's top: one closed chain or more.
fn rim(w: &World) -> Vec<GeoSel> {
    let e = model::find_by_name(w, "part").expect("part");
    let f = model::features_of(w, &e).expect("features");
    feature::chains(&f)
        .iter()
        .filter(|c| feature::chain_points(&f, c).iter().all(|p| (p[2] - H).abs() < 1e-6))
        .map(|c| GeoSel { entity: "part".into(), feature: FeatureSel::Chain(c.id) })
        .collect()
}

pub(super) fn trace() -> OpParams {
    OpParams::Trace {
        clearance_z: Height::fixed(25.0),
        retract_z: Some(Height::fixed(12.0)),
        top_z: Height::fixed(H),
        bottom_z: Height::fixed(H - 1.0),
        stepdown: 0.5,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        tilt: None,
        picks: Default::default(),
        edge: None,
    }
}

impl Doc {
    pub(super) fn make(&mut self, p: OpParams) {
        let picks = rim(&self.w);
        assert!(!picks.is_empty(), "the top rim has chains");
        self.h.execute(&self.w, CreateOperation::new(&self.w, "CHM", CONE, SrcRef::Selection(picks), p).expect("create"));
        self.generate();
    }

    pub(super) fn generate(&mut self) {
        self.h.execute(&self.w, GenerateOperation::new(&self.w, "CHM").expect("generate"));
    }

    pub(super) fn operation(&self) -> camcraft_app::schema::Operation {
        model::operation_of(&self.w, &model::find_by_name(&self.w, "CHM").expect("op")).expect("op")
    }

    pub(super) fn why(&self) -> Result<exact_ride::Ridden, &'static str> {
        exact_ride::judge(&self.w, "CHM", &self.operation())
    }

    /// The fidelity line of the program gate.
    pub(super) fn refusal(&self) -> Option<String> {
        model_fidelity::op_problem(&self.w, "CHM", &self.operation())
    }

    pub(super) fn keeps(&self, case: &str) {
        assert_eq!(self.refusal().as_deref(), Some(REFUSAL), "{case}: the refusal must stay, word for word");
    }
}

/// A chamfer document whose table `edit` changed.
pub(super) fn chamfered(edit: impl Fn(&mut BrepFaces)) -> Doc {
    let mut d = doc(edit);
    d.make(params());
    d
}

#[test]
fn a_chamfer_proved_on_the_exact_edges_passes_the_gate_and_says_so() {
    let d = chamfered(|_| ());
    let ridden = d.why().expect("proved");
    assert_eq!((ridden.edges, ridden.models.as_slice()), (4, &["part".to_owned()][..]));
    assert!(ridden.within_mm <= 0.01 && ridden.within_mm >= 0.002_5, "gap and rounding are counted: {ridden:?}");
    assert_eq!(d.refusal(), None);
    let gate = posting::verification_gate(&d.w);
    assert!(gate.is_empty(), "{gate:?}");
    let posted = posting::post_setup_unwritten(&d.w).expect("posts");
    let line = posted.program.lines().find(|l| l.to_uppercase().contains("EXACT EDGES")).unwrap_or_else(|| panic!("no header note:\n{}", posted.program));
    assert!(line.to_uppercase().contains("CHM RIDES 4 EDGES OF MODEL PART"), "{line}");
}

#[test]
fn a_trace_at_every_level_passes_and_conventional_and_inch_too() {
    let mut d = doc(|_| ());
    d.make(trace());
    d.why().expect("proved");
    assert_eq!(d.refusal(), None);
    let levels: std::collections::BTreeSet<i64> = model::toolpath_of(&d.w, &model::find_by_name(&d.w, "CHM").expect("op"))
        .expect("path")
        .path
        .moves
        .iter()
        .filter(|m| m.feed.is_some() && m.from.z == m.to.z)
        .map(|m| (m.to.z * 1000.0).round() as i64)
        .collect();
    assert_eq!(levels.len(), 2, "{levels:?}");
    let mut p = params();
    if let OpParams::Chamfer2D { climb, side, .. } = &mut p {
        (*climb, *side) = (false, Side::Auto);
    }
    let mut d = doc(|_| ());
    d.make(p);
    d.why().expect("conventional, side Auto");
    let mm = d.why().expect("mm").within_mm;
    d.h.execute(&d.w, SetUnits::new(&d.w, camcraft_app::units::Unit::Inches).expect("inch"));
    d.generate();
    assert!(d.why().expect("inch").within_mm > mm, "an inch word rounds coarser");
}

#[test]
fn every_edge_the_table_does_not_vouch_for_keeps_the_refusal() {
    let cases: [(&str, Edit); 12] = [
        ("a gap that was not measured", |t| t.edges[0].gap_mm = None),
        ("a gap over the budget", |t| t.edges[1].gap_mm = Some(0.0095)),
        ("a gap that leaves less than the rounding", |t| t.edges[0].gap_mm = Some(0.0089)),
        ("a seam", |t| t.edges[2].seam = true),
        ("a curve of no kind", |t| t.edges[1].curve = EdgeCurve::Other),
        ("a curve that was not read", |t| t.edges[3].curve = EdgeCurve::Unread),
        ("the edge of other faces", |t| t.edges[0].faces = vec![1, 2]),
        ("an edge of one face", |t| t.edges[0].faces = vec![0]),
        ("a tilted circle", |t| {
            if let EdgeCurve::Circle { axis, .. } = &mut t.edges[1].curve {
                *axis = [0.0, 0.002, 1.0];
            }
        }),
        ("a circle a little too large", |t| {
            if let EdgeCurve::Circle { radius, .. } = &mut t.edges[1].curve {
                *radius += 0.01;
            }
        }),
        ("an edge that climbs", |t| {
            if let EdgeCurve::Line { b, .. } = &mut t.edges[0].curve {
                b[2] -= 0.0015;
            }
        }),
        ("a half circle only", |t| {
            if let EdgeCurve::Circle { sweep, .. } = &mut t.edges[1].curve {
                *sweep = FRAC_PI_2;
            }
        }),
    ];
    for (case, edit) in cases {
        let d = chamfered(edit);
        assert!(d.why().is_err(), "{case}");
        d.keeps(case);
    }
}

/// The table may be wrong in a way that the mesh cannot show: the edges and
/// the ride agree, and both are off. Such a table must come from the reader.
#[test]
fn a_table_that_was_not_read_in_this_session_opens_nothing() {
    let mut d = chamfered(|_| ());
    assert_eq!(d.refusal(), None);
    let part = model::find_by_name(&d.w, "part").expect("part");
    let table = brep_faces::of(&d.w, &part).expect("table");
    // What the project loader, a copy and an undo do.
    brep_faces::set(&d.w, &part, Some(&table));
    assert!(brep_faces::of(&d.w, &part).is_some(), "the readouts keep the table");
    let op = model::find_by_name(&d.w, "CHM").expect("op");
    assert_eq!(status_of(&d.w, &op), OpStatus::Stale, "the path was made from a table that is not trusted now");
    d.keeps("a landed table");
    d.generate();
    assert_eq!(status_of(&d.w, &op), OpStatus::Ok);
    d.keeps("a landed table, generated again");
    brep_faces::set(&d.w, &part, None);
    d.keeps("no table");
}

#[test]
fn another_model_under_the_operation_keeps_the_refusal_until_it_is_generated_again() {
    let mut d = chamfered(|_| ());
    let (mesh, mut table) = plate();
    table.edges[1].gap_mm = Some(0.002);
    let next = UpdateModel::new(&d.w, "part", mesh).expect("update").with_brep_faces(Some(Arc::new(table)));
    d.h.execute(&d.w, next);
    let part = model::find_by_name(&d.w, "part").expect("part");
    model_fidelity::set_with_reason(&d.w, &part, Some(CHORD), false, CoarseCause::General);
    d.keeps("a replaced model");
    d.generate();
    assert_eq!(d.refusal(), None, "{:?}", d.why());
    let (mesh, _) = plate();
    d.h.execute(&d.w, UpdateModel::new(&d.w, "part", mesh).expect("update"));
    model_fidelity::set_with_reason(&d.w, &part, Some(CHORD), false, CoarseCause::General);
    d.generate();
    d.keeps("an update without a table");
}

#[test]
fn an_operation_edited_after_it_was_generated_keeps_the_refusal() {
    let mut d = chamfered(|_| ());
    let mut p = params();
    if let OpParams::Chamfer2D { width, .. } = &mut p {
        *width = 0.8;
    }
    d.h.execute(&d.w, EditOperationParams::new(&d.w, "CHM", p).expect("edit"));
    d.keeps("edited parameters");
    d.generate();
    assert_eq!(d.refusal(), None, "{:?}", d.why());
    let mut tool = model::tool_of(&d.w, &model::find_by_name(&d.w, CONE).expect("tool")).expect("tool");
    tool.flute_len -= 0.5;
    d.h.execute(&d.w, ChangeTool::new(&d.w, CONE, tool).expect("edit tool"));
    d.keeps("a tool changed after generation");
}

#[test]
fn the_kinds_and_settings_that_are_not_judged_keep_the_refusal() {
    let edited = |edit: &dyn Fn(&mut OpParams)| {
        let mut p = params();
        edit(&mut p);
        let mut d = doc(|_| ());
        d.make(p);
        d
    };
    let flat = edited(&|p| {
        if let OpParams::Chamfer2D { minimum_cone_radius, .. } = p {
            *minimum_cone_radius = 0.5;
        }
    });
    flat.keeps("a cone that starts past its tip");
    let high = edited(&|p| {
        if let OpParams::Chamfer2D { top_z, .. } = p {
            *top_z = Height::fixed(H + 0.02);
        }
    });
    high.keeps("a top height off the edge");
    let OpParams::Trace { clearance_z, retract_z, top_z, bottom_z, stepdown, feed, plunge_feed, climb, tilt, picks, .. } = trace() else { panic!("a trace") };
    let mut d = doc(|_| ());
    d.make(OpParams::Engrave { clearance_z, retract_z, top_z, bottom_z, stepdown, feed, plunge_feed, climb, tilt, picks });
    d.keeps("an engrave");
    let mut d = chamfered(|_| ());
    d.h.execute(&d.w, SetPostOptions::new(&d.w, PostOptions { smoothing: true, ..PostOptions::default() }).expect("smoothing"));
    d.keeps("smoothing");
}

#[test]
fn a_second_setup_keeps_the_refusal() {
    let mut d = chamfered(|_| ());
    for name in ["S1", "S2"] {
        d.h.execute(&d.w, CreateSetup::new(&d.w, Some(name), None).expect("setup"));
    }
    d.h.execute(&d.w, SetOperationSetup::new(&d.w, "CHM", Some("S2")).expect("move"));
    d.keeps("moved to a second setup");
    assert_eq!(d.why(), Err("only the first setup is judged"));
}

#[test]
fn a_post_that_writes_the_ride_in_another_way_is_refused_by_name() {
    let d = chamfered(|_| ());
    let dir = common_dir();
    let own = format!("{}\n// my own\n", posting::builtin_post_text("Fanuc").expect("Fanuc"));
    let said = posting::post_script(&d.w, &dir.join("own.nc"), &own).expect_err("a script of the user's own");
    assert!(said.contains("CHM") && said.contains("a post script of your own"), "{said}");
    let radius = std::iter::once(("useRadiusArcs".to_owned(), camcraft_app::post::options::OptionValue::Bool(true))).collect();
    let said = posting::post_setup_with_script_options(&d.w, &dir.join("r.nc"), Some(&radius)).expect_err("R words");
    assert!(said.contains("Use radius (R) arcs"), "{said}");
    posting::post_setup_with_script_options(&d.w, &dir.join("ok.nc"), None).expect("the shipped post writes it");
}

pub(super) fn common_dir() -> std::path::PathBuf {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("exact_ride_6594");
    std::fs::create_dir_all(&dir).expect("a folder");
    dir
}

#[test]
fn a_model_at_full_fidelity_rides_its_mesh_as_before() {
    let path = |with: bool| {
        let mut d = doc_at(None, |_| ());
        if !with {
            brep_faces::set(&d.w, &model::find_by_name(&d.w, "part").expect("part"), None);
        }
        d.make(params());
        let op = model::find_by_name(&d.w, "CHM").expect("op");
        (model::toolpath_of(&d.w, &op).expect("path").path, d.operation().stamp)
    };
    assert_eq!(path(true), path(false), "the table changes neither the moves nor the stamp");
}
