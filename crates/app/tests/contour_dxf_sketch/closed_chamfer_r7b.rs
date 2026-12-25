//! Stage-separated retained-outline regressions for sketch chamfer (#4649).
//! Gate map: covers app::commands::import_dxf, app::operation
//! (chamfer_sketch, contour_sketch_pick, generate), app::posting.
//! Provenance: synthetic polygons, circles and circular segments only.

use super::*;
use camcraft_app::geo2d::{Loop, Point2, Region};
use camcraft_app::geometry::{Point3, transform_point};

#[path = "closed_chamfer_r7b_touches.rs"]
mod touches;
#[path = "closed_chamfer_r7b_selection.rs"]
mod selection;
#[path = "r9-curve-limits.rs"]
mod sampled_curve_limits;

struct Chain {
    layer: &'static str,
    corners: Vec<Point2>,
    segments: usize,
}

struct Drawing {
    name: &'static str,
    entities: String,
    chains: Vec<Chain>,
}

struct Settings {
    join: Option<f64>,
    stock_center: Point2,
    placement: Point2,
    whole: bool,
    reverse: bool,
    side: Side,
    touch_contract: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self { join: Some(1e-5), stock_center: Point2::new(0.0, 0.0),
            placement: Point2::new(0.0, 0.0), whole: false, reverse: false, side: Side::Outside, touch_contract:false }
    }
}

#[derive(Clone, Copy)]
enum Expected<'a> {
    Refuse { reason: &'a str, labels: &'a [usize] },
    RefuseNamed { labels: &'a [usize] },
    Generate,
    GeneratePost(PostExpected),
}

#[derive(Clone, Copy)]
enum PostExpected {
    Clean,
    Crossing,
}

#[derive(Default)]
struct Batch(Vec<String>);

type CaseGrids = Vec<Vec<Vec<[i64;2]>>>;
type CaseSamples = Vec<Vec<Point2>>;

struct CaseOutput { failures: Vec<String>, grids: CaseGrids, samples: CaseSamples }

impl Batch {
    fn run(&mut self, case: &str, drawings: &[Drawing], settings: &Settings, expected: Expected<'_>) {
        self.run_grids(case,drawings,settings,expected);
    }

    fn run_grids(&mut self, case: &str, drawings: &[Drawing], settings: &Settings, expected: Expected<'_>) -> CaseGrids {
        let output=run_case(case,drawings,settings,expected);
        self.0.extend(output.failures);
        output.grids
    }

    fn run_samples(&mut self, case: &str, drawings: &[Drawing], settings: &Settings, expected: Expected<'_>) -> CaseSamples {
        let output=run_case(case,drawings,settings,expected);
        self.0.extend(output.failures);
        output.samples
    }
}

impl Drop for Batch {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            assert!(self.0.is_empty(), "case oracles failed after recording the complete matrix: {:?}",self.0);
        }
    }
}

fn require(failures: &mut Vec<String>, ok: bool, message: String) {
    if !ok { failures.push(message); }
}

fn polygon(layer: &'static str, points: &[(f64, f64)]) -> (String, Chain) {
    let mut text = format!("0\nLWPOLYLINE\n8\n{layer}\n90\n{}\n70\n1\n", points.len());
    for (x, y) in points { text.push_str(&format!("10\n{x}\n20\n{y}\n")); }
    (text, Chain { layer, corners: points.iter().map(|&(x, y)| Point2::new(x, y)).collect(), segments: points.len() })
}

fn drawing(name: &'static str, shape: (String, Chain)) -> Drawing {
    Drawing { name, entities: shape.0, chains: vec![shape.1] }
}

fn square(layer: &'static str, lo: f64, hi: f64) -> (String, Chain) {
    polygon(layer, &[(lo, lo), (hi, lo), (hi, hi), (lo, hi)])
}

fn record(case: &str, stage: &str, value: Value) {
    eprintln!("R7B_CASE {}", json!({"case":case, "stage":stage, "value":value}));
}

fn run_case(case: &str, drawings: &[Drawing], settings: &Settings, expected: Expected<'_>) -> CaseOutput {
    record(case, "input", json!({"join":settings.join,"operation_tolerance":0.01,"width":0.5,
        "tip_offset":0.0,"side":format!("{:?}",settings.side),"whole":settings.whole,
        "reverse":settings.reverse,"stock_center":[settings.stock_center.x,settings.stock_center.y],
        "placement":[settings.placement.x,settings.placement.y],"touch_contract":settings.touch_contract,
        "drawings":drawings.iter().map(|doc|json!({"name":doc.name,"entities":doc.entities,
            "chains":doc.chains.iter().map(|chain|json!({"layer":chain.layer,
                "kind":if chain.corners.is_empty(){"curve"}else{"straight"}})).collect::<Vec<_>>()})).collect::<Vec<_>>(),
        "outlines":drawings.iter().flat_map(|doc|doc.chains.iter().map(move |chain|json!({
            "profile":doc.name,"layer":chain.layer,"kind":if chain.corners.is_empty(){"curve"}else{"straight"},
            "dxf":dxf(&doc.entities)}))).collect::<Vec<_>>()}));
    let dir = tmp_dir(case);
    let world = new_world();
    let mut history = History::default();
    run(&world, &mut history, SetStock::new(&world,
        StockShape::Box { dx: 2000.0, dy: 2000.0, dz: 10.0 },
        Location { pos: Point3::new(settings.stock_center.x, settings.stock_center.y, 0.0), ..Location::default() }), "synthetic stock");
    let tool = catalog().into_iter().find(|(name, _)| *name == CHAMFER_TOOL).expect("cone").1;
    run(&world, &mut history, AddTool::new(&world, CHAMFER_TOOL, tool), "cone");
    let mut picks = Vec::new();
    let mut labels = Vec::new();
    let mut empty_labels = Vec::new();
    let mut grids = Vec::new();
    let mut samples = Vec::new();
    for doc in drawings {
        let path = write_dxf(&dir, &format!("{}.dxf", doc.name), &dxf(&doc.entities));
        let options = DxfOptions { join_tolerance: settings.join, ..Default::default() };
        let import = ImportDxf::new(&world, None, &path, &options);
        record(case, "import", json!({"profile":doc.name,"ok":import.is_ok(),"error":import.as_ref().err().map(ToString::to_string)}));
        run(&world, &mut history, import, "fixture import must retain both chains");
        run(&world, &mut history, camcraft_app::commands::MoveSketch::new(&world, doc.name,
            settings.placement.x, settings.placement.y, 0.0), "explicit source placement");
        let (entity, sketch) = sketch::find(&world, doc.name).expect("profile");
        let chains = sketch.data.chains().all().collect::<Vec<_>>();
        assert_eq!(chains.len(), doc.chains.len(), "{case}: import chain count");
        let pose = sketch::world_pose(&world, &entity).expect("stock top pose");
        for spec in &doc.chains {
            let chain = chains.iter().find(|chain| chain.layer() == spec.layer).expect("named imported chain");
            assert!(chain.is_closed(), "{case}: closed imported chain");
            assert_eq!(chain.segments().len(), spec.segments, "{case}: every authored segment survives");
            let curved = chain.segments().iter().any(|segment|
                !matches!(&segment.curve, camcraft_app::drawing::Entity2D::Line { .. }));
            assert_eq!(curved,spec.corners.is_empty(),"{case}: input kind matches the imported primitives");
            let local = chain.sample(0.01);
            for corner in &spec.corners {
                assert!(local.iter().any(|p| p.x == corner.x && p.y == corner.y),
                    "{case}: import lost authored corner {corner:?}");
            }
            record(case,"imported_chain",json!({"profile":doc.name,"layer":spec.layer,
                "segments":chain.segments().len(),"closed":chain.is_closed(),"kind":if curved{"curve"}else{"straight"},
                "local_sample":local.iter().map(|p|[p.x,p.y]).collect::<Vec<_>>(),
                "world_pose":[pose.pos.x,pose.pos.y,pose.pos.z]}));
            let points = local.iter().map(|p| {
                let p = transform_point(Point3::new(p.x, p.y, 0.0), pose.pos, pose.rot);
                Point2::new(p.x, p.y)
            }).collect::<Vec<_>>();
            let source = points.iter().map(|p| [p.x,p.y]).collect::<Vec<_>>();
            let bits = points.iter().map(|p| [p.x.to_bits(),p.y.to_bits()]).collect::<Vec<_>>();
            samples.push(points.clone());
            let region = Region::new(vec![Loop::new(points).expect("sampled loop")]);
            let pick = GeoSel { entity: doc.name.into(), feature: FeatureSel::SketchChain(chain.id()) };
            let label = camcraft_app::pick::geo_label(&world, &pick);
            record(case, "normalization", match &region {
                Ok(region) => json!({"label":label,"source":source,"source_bits":bits,
                    "grid":region.loops().iter().map(|ring| ring.points().iter().map(|p|
                        [(p.x*1e6).round() as i64,(p.y*1e6).round() as i64]).collect::<Vec<_>>()).collect::<Vec<_>>(),
                    "empty":region.is_empty(),"area":region.area()}),
                Err(error) => json!({"label":label,"source":source,"source_bits":bits,"error":error.to_string()}),
            });
            if region.as_ref().is_ok_and(Region::is_empty) { empty_labels.push(label.clone()); }
            grids.push(region.as_ref().map(|region|region.loops().iter().map(|ring|ring.points().iter().map(|p|
                [(p.x*1e6).round() as i64,(p.y*1e6).round() as i64]).collect::<Vec<_>>()).collect::<Vec<_>>()).unwrap_or_default());
            labels.push(label);
            picks.push(pick);
        }
    }
    if settings.reverse { picks.reverse(); }
    let mut params = chamfer_params();
    if let OpParams::Chamfer2D { side, minimum_cone_radius, tolerance, .. } = &mut params {
        *side = settings.side; *minimum_cone_radius = 0.0; *tolerance = 0.01;
    }
    let (unconsumed, problem) = operation::selection_account_fresh(&world, None, &picks, &params);
    record(case, if settings.whole { "planner_probe_selected_equivalent" } else { "planner" },
        json!({"ok":problem.is_none(),"rule":problem,"unconsumed":unconsumed,
            "whole_source_private_planner_directly_called":false}));
    let src = if settings.whole {
        assert_eq!(drawings.len(), 1);
        SrcRef::Entity(drawings[0].name.into())
    } else { SrcRef::Selection(picks) };
    run(&world, &mut history, CreateOperation::new(&world, "Break", CHAMFER_TOOL, src, params), "selected source");
    let command = GenerateOperation::new(&world, "Break");
    let error = command.as_ref().err().map(ToString::to_string);
    record(case, "generator_construction", json!({"ok":command.is_ok(),"error":error}));
    let generated = command.is_ok();
    if let Ok(command) = command { history.execute(&world, command); }
    let entity = model::find_by_name(&world, "Break").expect("operation");
    let cache = model::toolpath_of(&world, &entity);
    record(case, "generation", match &cache {
        Some(cache) => json!({"ran":true,"moves":cache.path.moves.len(),"breaks":cache.path.breaks.len(),"warnings":format!("{:?}",cache.warnings)}),
        None => json!({"ran":false,"result":"not run","construction_error":error}),
    });
    posting::post_set(&world, &camcraft_app::schema::PostRef::Named("Haas".into()));
    let posted = posting::post_setup_unwritten(&world);
    record(case, "post", match &posted {
        Ok(output) => json!({"ok":true,"lines":output.program.lines().count()}),
        Err(error) => json!({"ok":false,"error":error.to_string()}),
    });
    // All stages, including old-source generation/post, precede the oracle.
    let mut failures = Vec::new();
    match expected {
        Expected::Refuse { reason, labels: indices } => {
            require(&mut failures,error.is_some(),format!("{case}: required named early refusal"));
            if let Some(error) = &error {
                require(&mut failures,error.contains(reason),format!("{case}: wrong reason: {error}"));
                for &index in indices {
                    require(&mut failures,error.contains(&labels[index]),format!("{case}: missing {}: {error}",labels[index]));
                }
            }
            require(&mut failures,cache.is_none(),format!("{case}: refusal must leave no path"));
            require(&mut failures,posted.is_err(),format!("{case}: refused source cannot post"));
            if reason.contains("too thin") {
                require(&mut failures,empty_labels.len()==1,format!("{case}: exactly one singleton must be empty"));
            }
        }
        Expected::Generate => require(&mut failures,generated,format!("{case}: expected generation, got {error:?}")),
        Expected::RefuseNamed { labels:indices } => {
            require(&mut failures,error.is_some(),format!("{case}: required named refusal"));
            if let Some(error) = &error {
                for &index in indices {
                    require(&mut failures,error.contains(&labels[index]),format!("{case}: missing {}: {error}",labels[index]));
                }
            }
            require(&mut failures,cache.is_none() && posted.is_err(),format!("{case}: refusal has neither path nor post"));
        }
        Expected::GeneratePost(post) => {
            require(&mut failures,generated,format!("{case}: expected generation, got {error:?}"));
            match post {
                PostExpected::Clean => {
                    require(&mut failures,posted.as_ref().is_ok_and(|output|!output.program.is_empty()),format!("{case}: required nonempty clean normal post"));
                    require(&mut failures,cache.as_ref().is_some_and(|cache|!cache.warnings.iter().any(|w|w.blocks_post())),format!("{case}: clean control has no blocking warning"));
                }
                PostExpected::Crossing => {
                    let crossing_only = cache.as_ref().is_some_and(|cache| {
                        let blocking=cache.warnings.iter().filter(|w|w.blocks_post()).collect::<Vec<_>>();
                        !blocking.is_empty() && blocking.iter().all(|w|matches!(w,camcraft_app::verify::Warning::Crossing { .. }))
                    });
                    require(&mut failures,crossing_only,format!("{case}: required Crossing finding, with no substitute blocking warning"));
                    require(&mut failures,posted.as_ref().is_err_and(|error|error.to_string().contains("cross in XY")),format!("{case}: normal post must remain blocked by Crossing"));
                }
            }
        }
    }
    if generated {
        require(&mut failures,cache.is_some(),format!("{case}: successful construction must store a path"));
        if let Some(cache) = &cache {
            require(&mut failures,!cache.path.moves.is_empty(),format!("{case}: admitted path is nonempty"));
            require(&mut failures,cache.path.breaks.len()==labels.len(),format!("{case}: every admitted chain has a ride"));
        }
    }
    std::fs::remove_dir_all(dir).expect("remove synthetic fixture");
    CaseOutput { failures,grids,samples }
}
