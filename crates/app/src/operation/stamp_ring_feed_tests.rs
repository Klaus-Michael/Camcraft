//! Round-trip a cache with the stamp and feed of the pre-ring-feed law.
//! Provenance: our own staleness design and a shallow rectangular pocket.

use super::*;
use crate::commands::{
    AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock,
};
use crate::geometry::{Mesh, Point3, Triangle, cube};
use crate::machining2d::{AdaptiveMethod, PocketStrategy};
use crate::machining3d::Entry3D;
use crate::stock::StockShape;

const TOOL: &str = "EM-0600-4FL";
const FEED: f64 = 3000.0;

thread_local! {
    static SKIP_RING_FEED_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pub(in crate::operation::stamp) fn skip_salt() -> bool {
    SKIP_RING_FEED_SALT.with(std::cell::Cell::get)
}

/// The 50 × 40 × 10 stock with a 38 × 28 pocket and a floor at Z4.
fn part() -> Mesh {
    let p = Point3::new;
    let outer = cube(p(-25.0, -20.0, 0.0), p(25.0, 20.0, 10.0));
    let inner = cube(p(-19.0, -14.0, 4.0), p(19.0, 14.0, 10.0));
    let floor = cube(p(-19.0, -14.0, 0.0), p(19.0, 14.0, 4.0));
    let mut facets = outer.facets[0..2].to_vec();
    facets.extend_from_slice(&outer.facets[4..12]);
    facets.extend_from_slice(&floor.facets[2..4]);
    facets.extend(
        inner.facets[4..12]
            .iter()
            .map(|t| Triangle::new(t.a, t.c, t.b)),
    );
    let outer = [(-25.0, -20.0), (25.0, -20.0), (25.0, 20.0), (-25.0, 20.0)];
    let inner = [(-19.0, -14.0), (19.0, -14.0), (19.0, 14.0), (-19.0, 14.0)];
    let at = |(x, y)| p(x, y, 10.0);
    for k in 0..4 {
        let n = (k + 1) % 4;
        facets.push(Triangle::new(at(outer[k]), at(outer[n]), at(inner[n])));
        facets.push(Triangle::new(at(outer[k]), at(inner[n]), at(inner[k])));
    }
    Mesh::from_facets(facets)
}

fn params(strategy: PocketStrategy, feed_opt: bool) -> OpParams {
    OpParams::Pocket3D {
        pass_start: Default::default(),
        links: crate::links::Links::ROUGH3D,
        stepover: 2.5,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(20.0),
        retract_z: Some(Height::fixed(14.0)),
        top_z: Height::fixed(10.0),
        bottom_z: Height::fixed(4.0),
        stepdown: 3.0,
        feed: FEED,
        plunge_feed: 200.0,
        climb: true,
        strategy,
        entry: Entry3D::Plunge,
        helix_radius: 1.2,
        rest_rough: false,
        optimal_load: 0.05,
        feed_opt,
        shell: true,
        method: AdaptiveMethod::Spiral,
        picks: Default::default(),
    }
}

fn world() -> (World, History) {
    let world = crate::world::new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", part()));
    h.execute(
        &world,
        SetStock::new(
            &world,
            StockShape::Box {
                dx: 50.0,
                dy: 40.0,
                dz: 10.0,
            },
            Default::default(),
        )
        .expect("stock"),
    );
    let mut tool = crate::tools::catalog()
        .into_iter()
        .find(|(n, _)| *n == TOOL)
        .map(|(_, t)| t)
        .expect("tool");
    tool.cutting.clear();
    tool.tool_material = None;
    tool.feed = FEED;
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("add tool"));
    (world, h)
}

fn old_stamp(world: &World, op: &Operation) -> GenStamp {
    SKIP_RING_FEED_SALT.with(|c| c.set(true));
    let stamp = super::super::op_stamp(world, op, "R").expect("old stamp");
    SKIP_RING_FEED_SALT.with(|c| c.set(false));
    stamp
}

#[test]
fn old_ring_cache_is_stale_and_refuses_post_but_plain_rings_stay_valid() {
    for (strategy, affected) in [
        (PocketStrategy::Adaptive, true),
        (PocketStrategy::OffsetRings, false),
    ] {
        let (world, mut h) = world();
        h.execute(
            &world,
            CreateOperation::new(
                &world,
                "R",
                TOOL,
                SrcRef::Entity("part".into()),
                params(strategy, false),
            )
            .expect("create"),
        );
        h.execute(
            &world,
            GenerateOperation::new(&world, "R").expect("generate"),
        );
        let e = crate::model::find_by_name(&world, "R").expect("op");
        assert_eq!(status_of(&world, &e), OpStatus::Ok, "new cache");
        let mut op = crate::model::operation_of(&world, &e).expect("operation");
        if affected {
            let mut cache = crate::model::toolpath_of(&world, &e).expect("cache");
            // Recreate the prior ring law: planar cutting moves used the op feed.
            let ring_feed = FEED * camcraft_tools::cutting::thinning_factor(0.05);
            let mut changed = 0;
            for m in &mut cache.path.moves {
                if m.kind == crate::cl::MoveKind::Feed
                    && (m.from.z - m.to.z).abs() < 1e-8
                    && m.feed.is_some_and(|f| (f - ring_feed).abs() < 1e-6)
                {
                    m.feed = Some(FEED);
                    changed += 1;
                }
            }
            assert!(changed > 0, "fixture has offset shell ring feeds");
            e.entity_view(&world)
                .set(crate::schema::Toolpath::new(cache.path, cache.warnings));
        }
        op.stamp = Some(old_stamp(&world, &op));
        e.entity_view(&world).set(op);
        let dir = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).expect("project folder");
        let file = dir.path().join("old.camproj");
        crate::project::save(&world, &file).expect("save old cache");
        let back = crate::world::new_world();
        crate::project::load(&back, &file).expect("reopen old cache");
        let e = crate::model::find_by_name(&back, "R").expect("reloaded operation");
        if affected {
            assert_eq!(
                status_of(&back, &e),
                OpStatus::Stale,
                "old faster Adaptive ring cache must read Stale"
            );
            let err = crate::posting::post_setup_unwritten(&back)
                .map(|_| ())
                .expect_err("old ring cache must refuse to post");
            assert!(err.contains("R: inputs moved since generation"), "{err}");
            History::default().execute(
                &back,
                GenerateOperation::new(&back, "R").expect("regenerate"),
            );
            assert_eq!(status_of(&back, &e), OpStatus::Ok);
        } else {
            assert_eq!(
                status_of(&back, &e),
                OpStatus::Ok,
                "unaffected OffsetRings cache stays current"
            );
        }
        crate::posting::post_setup_unwritten(&back).expect("current cache posts");
    }
}

#[test]
fn only_ladder_kinds_with_adaptive_load_below_half_or_feed_optimization_move() {
    let (world, _) = world();
    let digest = |params: OpParams| {
        let op = Operation {
            tool: TOOL.into(),
            src: SrcRef::Entity("part".into()),
            params,
            stamp: None,
            setup: None,
            area: Default::default(),
            coolant: Default::default(),
            after: Default::default(),
            suppressed: false,
            spindle_rpm: None,
        };
        (
            old_stamp(&world, &op),
            super::super::op_stamp(&world, &op, "R").expect("new stamp"),
        )
    };
    for kind in [
        OpType::Pocket3D,
        OpType::MultiAxisRough,
        OpType::RotaryOffset,
    ] {
        for (strategy, load, affected) in [
            (PocketStrategy::Adaptive, 0.05, true),
            (PocketStrategy::Adaptive, 0.5, false),
            (PocketStrategy::OffsetRings, 0.05, false),
        ] {
            let mut p = seed_params(kind.ordinal());
            match &mut p {
                OpParams::Pocket3D {
                    strategy: s,
                    optimal_load,
                    feed_opt,
                    ..
                } => {
                    *s = strategy;
                    *optimal_load = load;
                    *feed_opt = false;
                }
                OpParams::MultiAxisRough {
                    strategy: s,
                    optimal_load,
                    ..
                }
                | OpParams::RotaryOffset {
                    strategy: s,
                    optimal_load,
                    ..
                } => {
                    *s = strategy;
                    *optimal_load = load;
                }
                _ => unreachable!(),
            }
            let (old, now) = digest(p);
            assert_eq!(old != now, affected, "{kind:?}, {strategy:?}, {load}");
        }
    }
    let (old, now) = digest(params(PocketStrategy::OffsetRings, true));
    assert_ne!(
        old, now,
        "feed optimisation can change another strategy's feeds too"
    );
    let (old, now) = digest(seed_params(OpType::Pocket.ordinal()));
    assert_eq!(old, now, "2D Pocket keeps its stamp");
}
