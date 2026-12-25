//! #4888: the V2 Circular against real jobs of the application: a circle over
//! the stock edge, steel beside and inside it, a stock that was faced or
//! carried, picks, an inch document, the staleness and the post hold. Every
//! V2 path is read by the independent measure.
//! Provenance: our own tests, specced from the jobs of the plan of the issue.

use super::measure::{Patch, measure};
use super::{CLEAR, EM6, EM10, Fix, OP, Part, Planned, base, block, cached, clean, generated, measure_job, params, path_of, refusal, under, world_of};
use camcraft_app::commands::{AlignPartToSetup, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, SetUnits, TagFixture};
use camcraft_app::geometry::feature::FaceKind;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::operation::planner_choice::{DEBUG_V2_PATHS, set_planner_choice};
use camcraft_app::operation::{self, FeatureSel, GeoSel, Height, OpParams, OpStatus, OpType, SrcRef};
use camcraft_app::setup_align::AlignPreset;
use camcraft_app::verify::Warning;
use camcraft_app::{model, posting, project, units::Unit};
use flecs_ecs::prelude::World;

/// The world of `f` with a tagged clamp from `lo` to `hi`, generated on V2.
fn with_clamp(f: &Fix, bx: [f64; 6]) -> (World, Planned) {
    let (world, mut h) = world_of(f, SrcRef::Stock);
    h.execute(&world, ImportModel::from_mesh("clamp", cube(Point3::new(bx[0], bx[1], bx[2]), Point3::new(bx[3], bx[4], bx[5]))));
    h.execute(&world, TagFixture::new(&world, "clamp", None).expect("tag"));
    let planned = generated(&world, &mut h, true);
    (world, planned)
}

/// Jobs 15 and 16: the circle runs past the edge of a block of 40 x 40, and steel in the reach of the tool.
#[test]
fn a_circle_past_the_stock_edge_is_planned_and_steel_in_reach_is_refused_by_its_name() {
    let edit = |p: &mut OpParams| {
        let OpParams::Circular { top_z, bottom_z, .. } = p else { return };
        (*top_z, *bottom_z) = (Height::fixed(12.0), Height::fixed(0.0)); // there is no model to read them from
    };
    let f = Fix { stock: [40.0, 40.0, 12.0], part: None, tool: EM10, edit };
    let (world, mut h) = world_of(&f, SrcRef::Stock);
    let planned = generated(&world, &mut h, true);
    clean("15: R25 on 40 x 40", &world, planned, &measure_job(&f));
    let (_, near) = with_clamp(&f, [21.0, -20.0, 0.0, 30.0, 20.0, 10.0]);
    let why = refusal(near, "15: a jaw beside the block");
    assert!(why.contains("off the fixture 'clamp'"), "{why}");
    // Out of the reach of the cutter and under the holder: planned, and the measure agrees.
    let far = [25.5, -20.0, 0.0, 35.0, 20.0, 10.0];
    let (world, planned) = with_clamp(&f, far);
    clean("15: a jaw 0.5 mm off", &world, planned, &super::measure::Job { jaws: vec![far], ..measure_job(&f) });
    // A clamp on the material inside the circle.
    let (_, inside) = with_clamp(&f, [-4.0, -4.0, 12.0, 4.0, 4.0, 20.0]);
    let why = refusal(inside, "16: a clamp inside the circle");
    assert!(why.contains("off the fixture 'clamp'"), "{why}");
}

fn add(world: &World, h: &mut History, name: &str, tool: &str, p: OpParams) {
    h.execute(world, CreateOperation::new(world, name, tool, SrcRef::Stock, p).expect("create"));
    h.execute(world, GenerateOperation::new(world, name).unwrap_or_else(|e| panic!("{name}: {e}")));
}

/// The Face of the block down to `z`.
fn face(world: &World, z: f64) -> OpParams {
    let mut p = operation::seed_params(OpType::Face.ordinal());
    operation::seed_for_tool(world, &mut p, &model::tool_of(world, &model::find_by_name(world, EM10).expect("tool")).expect("tool"));
    if let OpParams::Face { cut_z, clearance_z, top_z, stepdown, .. } = &mut p {
        (*cut_z, *clearance_z, *top_z, *stepdown) = (Height::fixed(z), Height::fixed(CLEAR), None, None);
    }
    p
}

/// Job 17: the block of 22 was faced to 20. With the model as the source the ladder starts there and no level is cut in
/// the air. With the Stock as the source the shared read of the stock at the start gives no answer on either planner: the
/// ladder starts at the raw top, and the path says so.
#[test]
fn a_faced_block_starts_the_ladder_at_the_face() {
    let f = Fix::seeded(EM10, 20.0, 22.0);
    for (src, levels) in [(SrcRef::Entity("part".into()), vec![15.0, 10.0, 5.0, 0.0]), (SrcRef::Stock, vec![17.0, 12.0, 7.0, 2.0, 0.0])] {
        let (world, mut h) = base(&f);
        set_planner_choice(&world, true);
        let first = face(&world, 20.0);
        add(&world, &mut h, "Face", EM10, first);
        h.execute(&world, CreateOperation::new(&world, OP, EM10, src.clone(), params(&world, &f)).expect("create"));
        let planned = generated(&world, &mut h, true);
        let said = matches!(&planned, Planned::Path(p) if p.notes.iter().any(|n| n.contains("raw stock top Z22.000")));
        assert_eq!(said, src == SrcRef::Stock, "the raw top is named");
        let r = clean("17: faced 22 to 20", &world, planned, &super::measure::Job { top: 20.0, ..measure_job(&f) });
        assert_eq!(r.levels, levels, "{src:?}");
    }
}

/// The block of 22 over a part of 14 with an operation ahead, then the Circular with the 6 mm mill: its shank (8 mm)
/// starts 15 mm up and reaches R26. `ahead` is made with the 10 mm mill.
fn after(f: &Fix, src: SrcRef, ahead: impl Fn(&World) -> OpParams) -> (World, Planned) {
    let (world, mut h) = base(f);
    set_planner_choice(&world, true);
    if f.tool != EM10 {
        let (_, t) = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == EM10).expect("catalog");
        h.execute(&world, camcraft_app::commands::AddTool::new(&world, EM10, t).expect("tool"));
    }
    let first = ahead(&world);
    add(&world, &mut h, "Ahead", EM10, first);
    h.execute(&world, CreateOperation::new(&world, OP, f.tool, src, params(&world, f)).expect("create"));
    let planned = generated(&world, &mut h, true);
    (world, planned)
}

/// A Circular of `radius` that lowers the block from 22 to `z`.
fn lowered(world: &World, f: &Fix, radius_to: f64, z: f64) -> OpParams {
    let mut p = params(world, &Fix { tool: EM10, ..f.clone() });
    if let OpParams::Circular { radius, bottom_z, top_z, .. } = &mut p {
        (*radius, *bottom_z, *top_z) = (radius_to, Height::fixed(z), Height::fixed(22.0));
    }
    p
}

/// "Face, then the hole": the whole block was faced from 22 to 14, so the shank that starts at 15 is free. The measure
/// reads the block at 14 and the whole tool against it. With the Stock and with the part as the source.
#[test]
fn a_block_faced_all_over_is_read_at_its_face_for_the_shank() {
    for src in [SrcRef::Stock, SrcRef::Entity("part".into())] {
        let f = Fix::seeded(EM6, 14.0, 22.0);
        let (world, planned) = after(&f, src.clone(), |w| face(w, 14.0));
        let r = clean_ahead("faced 22 to 14, short mill", &world, planned, &super::measure::Job { top: 14.0, ..measure_job(&f) }, src == SrcRef::Stock);
        assert_eq!(r.levels.last(), Some(&0.0), "{src:?}");
        // Without the Face the same job is refused at the raw top.
        let why = refusal(under(&f, true), "no Face");
        assert!(why.contains("the shank (Ø8.0)") && why.contains("stands up to Z22.000"), "{why}");
    }
}

/// `clean`, for a ladder that can start in the air: with the Stock as the source the levels start at the raw top.
fn clean_ahead(label: &str, world: &World, planned: Planned, j: &super::measure::Job, air: bool) -> super::measure::Report {
    if !air {
        return clean(label, world, planned, j);
    }
    let path = path_of(planned, label);
    let r = measure(&path.moves, j);
    assert_eq!(r.problems(j), vec!["air level"], "{label}: {}", r.line());
    r
}

/// Each band is read in its own reach: a block of 70 was lowered to 60 in a disc of R40 over the hole. The whole hole is at
/// 60, and the holder (it starts 62 mm up) is free over it; but the holder reaches R42, where the block stands at 70.
#[test]
fn a_rib_in_the_reach_of_the_holder_alone_is_not_missed() {
    let edit = |p: &mut OpParams| {
        let OpParams::Circular { clearance_z, .. } = p else { return };
        *clearance_z = Height::fixed(100.0);
    };
    let f = Fix { edit, ..Fix::seeded(EM10, 60.0, 70.0) };
    let low = |r: f64| {
        let ahead = |w: &World| {
            let mut p = params(w, &f);
            if let OpParams::Circular { radius, bottom_z, top_z, .. } = &mut p {
                (*radius, *bottom_z, *top_z) = (r, Height::fixed(60.0), Height::fixed(70.0));
            }
            p
        };
        after(&f, SrcRef::Entity("part".into()), ahead)
    };
    let why = refusal(low(40.0).1, "a rib at R40");
    assert!(why.contains("the holder (Ø44.0)") && why.contains("stands up to Z70.000"), "{why}");
    // A disc over the whole block: the same job is planned.
    let j = super::measure::Job { top: 60.0, clearance: 100.0, ..measure_job(&f) };
    let (world, planned) = low(80.0);
    clean("a block lowered all over", &world, planned, &j);
}

/// Job 18: an operation ahead lowered only a disc over the hole and left a rib beside it. The ladder starts low. The
/// shank is read against all that stands in its own reach, and not farther: R26 is inside a disc of R40, and a disc of
/// R28 leaves the corners of that box at the raw top.
#[test]
fn a_block_lowered_only_over_the_hole_starts_low_and_keeps_its_rib_for_the_shank() {
    let part = SrcRef::Entity("part".into());
    let job = |f: &Fix, r: f64| super::measure::Job { patches: vec![Patch::Disc([0.0, 0.0, r], 14.0)], ..measure_job(f) };
    for tool in [EM10, EM6] {
        let f = Fix::seeded(tool, 14.0, 22.0);
        let (world, planned) = after(&f, part.clone(), |w| lowered(w, &f, 40.0, 14.0));
        let r = clean(&format!("18: a rib at R40, {tool}"), &world, planned, &job(&f, 40.0));
        assert_eq!(r.levels, vec![9.0, 4.0, 0.0], "the ladder starts at the lowered floor");
    }
    let f = Fix::seeded(EM6, 14.0, 22.0);
    let (_, near) = after(&f, part, |w| lowered(w, &f, 28.0, 14.0));
    let why = refusal(near, "18: a rib at R28");
    assert!(why.contains("the shank (Ø8.0)") && why.contains("stands up to Z22.000"), "{why}");
    // Contact: at 15 the shank rests on the block, and the shared shank law says so too.
    let why = refusal(under(&Fix::seeded(EM6, 15.0, 15.0), true), "18: contact");
    assert!(why.contains("the shank (Ø8.0)"), "{why}");
}

/// Job 19: the second setup gets the block turned over, as the first one left it: 2 mm stand over the part.
#[test]
fn a_block_carried_from_a_first_setup_starts_at_its_true_top() {
    let f = Fix::seeded(EM10, 20.0, 22.0);
    let (world, mut h) = base(&Fix { stock: [100.0, 100.0, 22.0], ..f.clone() });
    set_planner_choice(&world, true);
    // The stock is from Z-2 to Z20 about a part from Z0 to Z20: turned over, it is from Z0 to Z22.
    let at = camcraft_app::schema::Location { pos: Point3::new(0.0, 0.0, -2.0), ..Default::default() };
    h.execute(&world, camcraft_app::commands::SetStock::new(&world, camcraft_app::stock::StockShape::Box { dx: 100.0, dy: 100.0, dz: 22.0 }, at).expect("stock"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    let first = face(&world, 20.0);
    h.execute(&world, CreateOperation::new(&world, "Face", EM10, SrcRef::Stock, first).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "Face").expect("face"));
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    h.execute(&world, AlignPartToSetup::preset(&world, "Setup2", AlignPreset::FlipX).expect("flip"));
    h.execute(&world, CreateOperation::new(&world, OP, EM10, SrcRef::Stock, params(&world, &f)).expect("create"));
    let planned = generated(&world, &mut h, true);
    let r = clean("19: carried", &world, planned, &measure_job(&f));
    assert_eq!(r.levels, vec![17.0, 12.0, 7.0, 2.0, 0.0]);
}

/// The planar face of the part that looks up at `z`.
fn pick(world: &World, z: f64) -> SrcRef {
    let e = model::find_by_name(world, "part").expect("part");
    let faces = model::features_of(world, &e).expect("features").faces.clone();
    let id = faces.iter().filter(|f| matches!(f.kind, FaceKind::Planar) && f.normal[2] > 0.5).find(|f| (f.offset - z).abs() < 1e-6).map(|f| f.id).expect("the face");
    SrcRef::Selection(vec![GeoSel { entity: "part".into(), feature: FeatureSel::Face(id) }])
}

fn gouges(world: &World) -> usize {
    let e = model::find_by_name(world, OP).expect("op");
    model::toolpath_of(world, &e).expect("path").warnings.iter().filter(|w| matches!(w, Warning::Gouge { .. })).count()
}

/// Jobs 13 and 23: a picked blind floor with 32 sides, half a micron off the lattice, 0.3 mm left on the wall and a
/// Bottom offset of 0.2: the arcs stand on the fitted circle and the shared laws say what they say on the old planner.
#[test]
fn a_picked_round_floor_hands_its_circle_and_its_allowances_are_exact() {
    for (label, sides, at) in [("13: 128 sides", 128, [0.0, 0.0]), ("23: 32 sides off the lattice", 32, [3.000_000_5, -2.000_000_5])] {
        let part = Part { half: 40.0, top: 20.0, radius: 18.0, floor: 8.0, sides, at };
        let edit = |p: &mut OpParams| {
            let OpParams::Circular { center, radius, bottom_z, top_z, stock_to_leave, .. } = p else { return };
            (*center, *radius) = (camcraft_app::geo2d::Point2::new(30.0, 30.0), 3.0); // the pick rules, not these
            (*top_z, *bottom_z, *stock_to_leave) = (Height::fixed(20.0), Height::fixed(8.2), 0.3);
        };
        let f = Fix { stock: [100.0, 100.0, 20.0], tool: EM10, part: Some(part), edit };
        let (world, mut h) = base(&f);
        let src = pick(&world, 8.0);
        h.execute(&world, CreateOperation::new(&world, OP, EM10, src, params(&world, &f)).expect("create"));
        let old = generated(&world, &mut h, false);
        let (old, said) = (path_of(old, label), gouges(&world));
        let new = path_of(generated(&world, &mut h, true), label);
        let j = super::measure::Job { c: at, bore: 18.0, floor: 8.2, ..measure_job(&f) };
        let r = measure(&new.moves, &j);
        eprintln!("V2 | {label} | {}", r.line());
        assert_eq!(r.problems(&j), Vec::<&str>::new(), "{label}: {}", r.line());
        assert_eq!(gouges(&world), said, "{label}: the shared laws read both paths alike");
        assert!(!old.moves.is_empty());
    }
}

/// Job 22: the round top of a boss is picked. A Circular would cut the boss away: the part law convicts the path on
/// each planner and nothing is posted.
#[test]
fn a_picked_boss_top_is_convicted_by_the_part_law_on_both_planners() {
    let part = Part { half: 40.0, top: 12.0, radius: 30.0, floor: 4.0, sides: 64, at: [0.0, 0.0] };
    let edit = |p: &mut OpParams| {
        let OpParams::Circular { bottom_z, top_z, .. } = p else { return };
        (*top_z, *bottom_z) = (Height::fixed(20.0), Height::fixed(4.0));
    };
    let f = Fix { stock: [100.0, 100.0, 20.0], tool: EM10, part: None, edit };
    for v2 in [false, true] {
        let (world, mut h) = base(&f);
        // A pocket of R30 and a boss of R20 in it, 14 high: one mesh of two closed shells that share no face.
        let mut facets = block(part);
        let boss = |z0: f64, z1: f64, r: f64| {
            let at = move |i: usize, z: f64| {
                let a = std::f64::consts::TAU * (i % 64) as f64 / 64.0;
                Point3::new(r * a.cos(), r * a.sin(), z)
            };
            let t = camcraft_app::geometry::Triangle::new;
            (0..64).flat_map(move |i| {
                let j = i + 1;
                [
                    t(at(i, z0), at(j, z0), at(j, z1)),
                    t(at(i, z0), at(j, z1), at(i, z1)),
                    t(Point3::new(0.0, 0.0, z1), at(i, z1), at(j, z1)),
                    t(Point3::new(0.0, 0.0, z0), at(j, z0), at(i, z0)),
                ]
            })
        };
        facets.extend(boss(2.0, 16.0, 20.0));
        h.execute(&world, ImportModel::from_mesh("part", camcraft_app::geometry::Mesh::from_facets(facets)));
        let src = pick(&world, 16.0);
        h.execute(&world, CreateOperation::new(&world, OP, EM10, src, params(&world, &f)).expect("create"));
        let path = path_of(generated(&world, &mut h, v2), "22");
        assert!(!path.moves.is_empty() && gouges(&world) > 0, "v2 = {v2}: the boss is cut away and nothing says so");
        let out = std::env::temp_dir().join(format!("camcraft-4888-boss-{v2}-{}.nc", std::process::id()));
        assert!(posting::post_setup(&world, &out).is_err(), "v2 = {v2}: never posted");
        let _ = std::fs::remove_file(&out);
    }
}

/// Job 25: an inch document gives the same moves in mm.
#[test]
fn an_inch_document_gets_the_same_v2_circular() {
    let f = Fix::seeded(EM10, 20.0, 22.0);
    let metric = path_of(under(&f, true), "metric");
    let (world, mut h) = world_of(&f, SrcRef::Stock);
    h.execute(&world, SetUnits::new(&world, Unit::Inches).expect("inch"));
    assert_eq!(path_of(generated(&world, &mut h, true), "inch").moves, metric.moves);
}

type Edit = fn(&mut OpParams);

/// The settings that V2 refuses, through the application: named, with no path, and the old path stays current.
#[test]
fn each_setting_that_v2_circular_does_not_plan_is_refused_and_keeps_the_old_path() {
    let cases: [(&str, Edit); 4] = [
        ("Vault", |p| if let OpParams::Circular { vault, .. } = p { *vault = true }),
        ("Outside", |p| if let OpParams::Circular { pass_start, .. } = p { *pass_start = camcraft_app::machining2d::PassStart::Outside }),
        ("Ramp entry", |p| if let OpParams::Circular { entry, .. } = p { *entry = camcraft_app::machining3d::Entry3D::Ramp }),
        ("start or exit picks", |p| if let OpParams::Circular { picks, .. } = p { picks.start.push(camcraft_app::path_picks::PathPick::xy(camcraft_app::geo2d::Point2::new(1.0, 2.0))) }),
    ];
    for (words, edit) in cases {
        let f = Fix { edit, ..Fix::seeded(EM10, 20.0, 20.0) };
        let why = refusal(under(&f, true), words);
        assert!(why.contains(words) && why.contains(&format!("turn {DEBUG_V2_PATHS} off")), "{why}");
        let (world, mut h) = world_of(&f, SrcRef::Stock);
        path_of(generated(&world, &mut h, false), words);
        set_planner_choice(&world, true);
        assert_eq!(operation::status_of(&world, &model::find_by_name(&world, OP).expect("op")), OpStatus::Ok, "{words}: V2 cannot plan it, so the old path is current");
    }
}

/// A path of one planner is stale under the other, also in a file that is opened again; a V2 path is never posted.
#[test]
fn a_circular_of_one_planner_is_stale_under_the_other_and_a_v2_one_is_held_at_the_post() {
    let f = Fix::seeded(EM10, 20.0, 20.0);
    for start_v2 in [false, true] {
        let (world, mut h) = world_of(&f, SrcRef::Stock);
        path_of(generated(&world, &mut h, start_v2), "stale");
        let file = std::env::temp_dir().join(format!("camcraft-4888-{start_v2}-{}.camproj", std::process::id()));
        project::save(&world, &file).expect("save");
        for open_v2 in [false, true] {
            let back = camcraft_app::world::new_world();
            set_planner_choice(&back, open_v2);
            project::load(&back, &file).expect("load");
            let want = if open_v2 == start_v2 { OpStatus::Ok } else { OpStatus::Stale };
            assert_eq!(operation::status_of(&back, &model::find_by_name(&back, OP).expect("op")), want, "saved under {start_v2}, opened under {open_v2}");
            assert_eq!(cached(&back).map(|p| p.moves.len()), cached(&world).map(|p| p.moves.len()));
        }
        let _ = std::fs::remove_file(&file);
        let out = std::env::temp_dir().join(format!("camcraft-4888-post-{start_v2}-{}.nc", std::process::id()));
        let posted = posting::post_setup(&world, &out).map(|_| ()).map_err(|e| e.to_string());
        if start_v2 {
            let why = posted.expect_err("a V2 path is held");
            assert!(why.contains("experimental") && why.contains(DEBUG_V2_PATHS) && !out.exists(), "{why}");
        } else {
            assert_eq!(posted, Ok(()), "the old path of the same job posts");
        }
        let _ = std::fs::remove_file(&out);
    }
}

/// Stepdowns that a machinist types. The rapid stops 2 mm over the material, and the converter reaches the same height by
/// another sum: a rounding step between the two is no move.
#[test]
fn plain_stepdowns_are_planned() {
    let f = Fix::seeded(EM10, 20.0, 22.0);
    for down in [0.8, 2.1, 2.6, 3.1, 3.6, 7.2] {
        let (world, mut h) = base(&f);
        let mut p = params(&world, &f);
        if let OpParams::Circular { stepdown, .. } = &mut p {
            *stepdown = down;
        }
        h.execute(&world, CreateOperation::new(&world, OP, EM10, SrcRef::Stock, p).expect("create"));
        let path = path_of(generated(&world, &mut h, true), &format!("stepdown {down}"));
        assert!(!path.moves.is_empty());
    }
}
