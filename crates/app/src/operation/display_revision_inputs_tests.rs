//! A direct write of a record that a kept display answer reads moves the
//! revision, also when no command of the history wrote it.
//! Provenance: CamCraft's frame cost rule (#2238).

use std::sync::Arc;

use camcraft_geometry::drawing::{Entity2D as Primitive, ImportSummary, LayeredEntity as LayeredPrimitive, Unit, Units as DxfUnits};
use camcraft_geometry::geo2d::Point2;
use camcraft_geometry::sketch_data::{SketchData, SourceUnits};
use camcraft_geometry::thread_scan::ScanState;
use camcraft_tools::spun::{SpunPoint, SpunProfile};
use flecs_ecs::core::DataComponent;
use flecs_ecs::prelude::{ComponentId, Entity, World};

use crate::model;
use crate::modeled_threads::{ModeledThreads, ThreadRecord};
use crate::operation::display_revision;
use crate::operation::types::{AfterOperation, GenStamp};
use crate::schema::{
    CoarseCause, DocumentComponents, DocumentWorkOffset, FidelityVouched, GenFailure, GeometryDef, ModelGroupDef, Name, OperationMeta, PatternDef,
    PatternKind, PatternOrder, PostOptions, PostScriptOptions, ProgramEntry, ProgramInfo, ReducedFidelity, Revision, Sketch, StockMaterial, ToolAssembly,
    ToolCutter, Units, WorkMaterialDef,
};
use crate::tools::WorkMaterial;
use crate::world::new_world;

#[test]
fn a_direct_write_moves_the_revision_and_a_read_does_not() {
    let world = new_world();
    let e = model::spawn(&world, "Mark");
    let first = display_revision(&world);
    assert_eq!(display_revision(&world), first, "a read moves nothing");
    let moved = |what: &str, write: &dyn Fn()| {
        let before = display_revision(&world);
        write();
        assert_ne!(display_revision(&world), before, "{what}");
    };
    // Every record that `observe` lists: its write and its end.
    macro_rules! each {
        ($($record:expr),+ $(,)?) => {{
            $({
                let record = std::cell::RefCell::new(Some($record));
                let name = stringify!($record);
                moved(name, &|| {
                    if let Some(r) = record.borrow_mut().take() {
                        e.entity_view(&world).set(r);
                    }
                });
                moved(name, &|| end(&world, &e, &$record));
            })+
        }};
    }
    each![
        Name("Other".into()),
        Revision(7),
        StockMaterial(WorkMaterial::ALL[0]),
        crate::tool_body::build_spun(outline()),
        ToolCutter { spun: outline() },
        ToolAssembly(Vec::new()),
        DocumentComponents::default(),
        OperationMeta { order: Some(2), ..Default::default() },
        GenFailure { stamp: GenStamp(1), message: "no".into(), at: None, ahead: false, field: None },
        ProgramEntry { action: AfterOperation::None, setup: None, suppressed: false },
        PatternDef {
            setup: None,
            suppressed: false,
            order_mode: PatternOrder::ByTool,
            kind: PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 2, spacing: 5.0 },
            members: Vec::new(),
            disabled_instances: Vec::new(),
            turn: None,
        },
        ModelGroupDef { label: "Group".into(), order: 1, members: Vec::new() },
        GeometryDef { label: "Picks".into(), order: 1, items: Vec::new() },
        Sketch { setup: None, data: Arc::new(circle()), recipe: None },
        ReducedFidelity { chord_mm: 0.1, file_tolerance: false, cause: CoarseCause::General },
        FidelityVouched { by: "me".into(), rev: 1 },
        Units::default(),
        PostOptions::default(),
        PostScriptOptions::default(),
        ProgramInfo::default(),
        DocumentWorkOffset::default(),
        WorkMaterialDef::default(),
        ModeledThreads { rev: 1, len: 1, record: Arc::new(ThreadRecord { state: ScanState::Complete, assumed_mm: None, threads: Vec::new() }), replaced: None },
    ];
}

/// Take the record of the type of `_like` away.
fn end<T: ComponentId + DataComponent>(world: &World, e: &Entity, _like: &T) {
    e.entity_view(world).remove(world.component::<T>());
}

fn outline() -> SpunProfile {
    SpunProfile::new(vec![SpunPoint::line(0.0, 0.0), SpunPoint::line(0.0, 5.0), SpunPoint::line(20.0, 5.0), SpunPoint::line(20.0, 0.0)]).expect("a pin")
}

fn circle() -> SketchData {
    let shape = LayeredPrimitive { layer: "outline".into(), primitive: Primitive::Circle { center: Point2::default(), radius: 4.0 } };
    let units = SourceUnits { stated: DxfUnits::Known(Unit::Millimeters), applied: Unit::Millimeters };
    SketchData::from_parts(vec![shape], Vec::new(), units, None, ImportSummary::default()).expect("a circle")
}
