use super::*;

pub(super) fn identity_rotation() -> [f64; 4] {
    IDENTITY_Q
}

pub(super) fn is_unrevised(rev: &u64) -> bool {
    *rev == 0
}

pub(super) fn corrupt(msg: impl Into<String>) -> ProjectError {
    ProjectError::Corrupt(msg.into())
}

pub(super) fn facets_to_dto(tris: &[Triangle]) -> Vec<[[f64; 3]; 3]> {
    tris.iter()
        .map(|t| {
            [
                [t.a.x, t.a.y, t.a.z],
                [t.b.x, t.b.y, t.b.z],
                [t.c.x, t.c.y, t.c.z],
            ]
        })
        .collect()
}

pub(super) fn dto_to_facets(v: Vec<[[f64; 3]; 3]>) -> Vec<Triangle> {
    v.into_iter()
        .map(|t| {
            Triangle::new(
                Point3::new(t[0][0], t[0][1], t[0][2]),
                Point3::new(t[1][0], t[1][1], t[1][2]),
                Point3::new(t[2][0], t[2][1], t[2][2]),
            )
        })
        .collect()
}

pub fn collect(world: &World) -> ProjectFile {
    let entities: Vec<EntityDto> = model::named_entities(world)
        .into_iter()
        .map(|(name, entity)| {
            let loc = model::transform_of(world, &entity).unwrap_or_default();
            let kind = if model::is_stock(world, &entity) {
                Some(EntityKind::Stock)
            } else if model::is_wcs(world, &entity) {
                Some(EntityKind::Wcs)
            } else if model::is_tool(world, &entity) {
                Some(EntityKind::Tool)
            } else if model::is_operation(world, &entity) {
                Some(EntityKind::Operation)
            } else if model::is_setup(world, &entity) {
                Some(EntityKind::Setup)
            } else if crate::program_entry::is_entry(world, &entity) {
                Some(EntityKind::Entry)
            } else if crate::pattern_folder::is_pattern(world, &entity) {
                Some(EntityKind::Pattern)
            } else if crate::model_group::is_group(world, &entity) {
                Some(EntityKind::ModelGroup)
            } else if crate::sketch::is_sketch(world, &entity) {
                Some(EntityKind::Sketch)
            } else if crate::shared_geometry::is_geometry(world, &entity) {
                Some(EntityKind::Geometry)
            } else {
                None
            };
            let stock = model::stock_def_of(world, &entity).map(|s| StockDto::from_shape(&s));
            // #2016: a library holder is written as its reference.
            let (holder, body) = crate::tool_body::body_of(world, &entity)
                .map_or((None, None), |b| super::tool_body_wire::body_to_dto(&b));
            let tool = model::tool_of(world, &entity).map(|t| ToolDto {
                number: model::tool_number_of(world, &entity),
                body,
                holder,
                cutter: crate::tool_cutter::cutter_of(world, &entity)
                    .map(|c| super::tool_body_wire::spun_to_dto(&c)),
                // #3645: the tool's component stack, by row id.
                assembly: crate::tool_assembly::assembly_of(world, &entity)
                    .map(|a| super::assembly_wire::assembly_to_dto(&a)),
                ..ToolDto::from_tool(&t)
            });
            // The setup payload only ever rides a setup row (the kind test
            // above and the component below are the same SetupDef).
            let setup = if matches!(kind, Some(EntityKind::Setup)) {
                entity
                    .entity_view(world)
                    .try_get::<&SetupDef>(|d| SetupDto {
                        stock: d.stock.clone(),
                        wcs: WcsDto::One(d.wcs.clone()),
                        datum_from: d.datum_from.clone(),
                        work_offset: d.work_offset.map(crate::project::work_offset_text),
                        part_alignment: d.part_alignment.as_ref().map(AlignmentDto::from_location),
                        machine: d.machine.as_ref().map(SetupMachineDto::from_def),
                        post: d.post.as_ref().map(SetupPostDto::from_ref),
                        post_source: super::post_source_dto::write(d.post.as_ref(), d.post_source),
                        relative_to: d.relative_to.clone(),
                        stock_source: d.stock_source.map(|s| s.word().to_string()),
                        post_options: d.post_options.as_ref().map(SetupPostOptionsDto::from_options),
                        post_properties: d.post_properties.as_ref().map(|p| p.by_post.clone()),
                        nose_to_axis: d.nose_to_axis.filter(|v| v.is_finite()),
                        workholding_max_rpm: d.workholding_max_rpm,
                        sheet_job: d.sheet_job,
                        part_in_spindle: d.part_in_spindle.clone(),
                        trunnion_pivot: d.trunnion_pivot,
                        work_datum: d.work_datum,
                        wcs_from_pivot: d.wcs_from_pivot,
                        order: d.order,
                    })
            } else {
                None
            };
            // The fixture marker rides whatever model it tags; the kind
            // test above deliberately does NOT look at it (a fixture is
            // a model, not a kind).
            let fixture = entity
                .entity_view(world)
                .try_get::<&FixtureDef>(|d| FixtureDto {
                    setup: d.setup.clone(),
                    fixed: d.fixed,
                    vise: d.vise.as_ref().and_then(super::fixture_keys::vise_value),
                    accessory: d.accessory.as_ref().and_then(super::fixture_keys::accessory_value),
                    hangs: d.hangs.as_ref().and_then(|h| serde_json::to_value(h).ok()),
                    plate: super::plate_dto::plate_value(&d.plate),
                    on_plate: super::plate_dto::on_plate_value(&d.plate),
                    mod_jaw: super::modvise_dto::value(d.mod_jaw.as_ref()),
                    profile: d.profile.as_ref().and_then(super::fixture_keys::profile_value),
                    gap_word: d.gap_word.as_ref().and_then(|w| serde_json::to_value(w).ok()),
                });
            let op_meta = model::operation_meta_of(world, &entity);
            let operation = model::operation_of(world, &entity).map(|op| OperationDto {
                label: op_meta.label,
                order: op_meta.order,
                places_follow: crate::commands::turn_places::follows(world, &op, &op_meta.needs_review),
                needs_review: op_meta.needs_review,
                setup_work_offset_probe: op_meta.setup_work_offset_probe,
                tool: op.tool,
                src: match &op.src {
                    SrcRef::Stock => SrcDto::Stock,
                    SrcRef::Entity(name) => SrcDto::Entity { name: name.clone() },
                    SrcRef::Selection(items) => SrcDto::Selection {
                        items: items.iter().map(geo_sel_dto).collect(),
                    },
                },
                params: ParamsDto::from_params(&op.params),
                stamp: op.stamp.map(|g| g.0),
                cache: model::toolpath_of(world, &entity).map(|c| PathDto::from_cache(&c)),
                cache_gz: None,
                area: AreaDto::from_controls(&op.area),
                coolant: op.coolant,
                after: op.after,
                suppressed: op.suppressed,
                spindle_rpm: op.spindle_rpm,
                setup: op.setup,
                failure: crate::operation::failure_of(world, &entity).as_ref().map(super::FailureDto::from_failure),
                probe_results: crate::operation::probe_results_of(world, &entity)
                    .as_ref()
                    .map(super::ProbeResultsDto::from_results),
            });
            // Parametric stock regenerates its facets on load; offsets, tools,
            // operations and setups never have geometry, so none writes a
            // facet array.
            let facets = match &kind {
                Some(EntityKind::Wcs)
                | Some(EntityKind::Tool)
                | Some(EntityKind::Operation)
                | Some(EntityKind::Setup)
                | Some(EntityKind::Sketch)
                | Some(EntityKind::Entry)
                | Some(EntityKind::Pattern)
                | Some(EntityKind::ModelGroup)
                | Some(EntityKind::Geometry) => None,
                Some(EntityKind::Stock)
                    if matches!(
                        stock,
                        Some(StockDto::Box { .. }) | Some(StockDto::Cylinder { .. })
                    ) =>
                {
                    None
                }
                _ => model::facets_of(world, &entity).map(|t| facets_to_dto(&t)),
            };
            // #1094: the mark, as set, with its print (the verdict checks
            // the print against the loaded model, so a stale one stays void).
            let mark = entity
                .entity_view(world)
                .try_get::<&crate::schema::StockSourceOnly>(|f| f.clone())
                .filter(|f| matches!(&stock, Some(StockDto::FromModel { source }) if *source == f.source))
                .map(|f| f.print);
            EntityDto {
                name,
                translation: [loc.pos.x, loc.pos.y, loc.pos.z],
                rotation: loc.rot,
                facets,
                // The counter moves on models and stocks (every facet
                // landing); everywhere else it reads 0 and omits itself.
                rev: model::rev_of(world, &entity),
                coarse_mm: crate::model_fidelity::chord_of(world, &entity)
                    .filter(|c| !crate::model_fidelity::is_unknown(*c)),
                fidelity_unknown: crate::model_fidelity::chord_of(world, &entity)
                    .is_some_and(crate::model_fidelity::is_unknown),
                file_tolerance: crate::model_fidelity::file_tolerance_of(world, &entity),
                coarse_cause: crate::model_fidelity::cause_of(world, &entity),
                mesh_open: crate::mesh_open::hole_of(world, &entity),
                solids: kind.is_none().then(|| crate::mesh_solids::to_wire(&crate::mesh_solids::of(world, &entity))).flatten(),
                fidelity_vouched: kind.is_none().then(|| super::VouchDto::of(world, &entity)).flatten(),
                facet_budget: crate::model_fidelity::budget_of(world, &entity),
                step_source: kind.is_none().then(|| crate::step_source::of(world, &entity)).flatten(),
                source: kind
                    .is_none()
                    .then(|| crate::model_source::of(world, &entity))
                    .flatten()
                    .map(|s| super::SourceDto::of(&s)),
                source_faces: kind.is_none().then(|| super::source_faces_dto::collect(world, &entity)).flatten(),
                brep_faces: kind.is_none().then(|| super::brep_faces_dto::collect(world, &entity)).flatten(),
                modeled_threads: kind.is_none().then(|| super::modeled_threads_dto::collect(world, &entity)).flatten(),
                kind,
                copied_stock: model::is_stock(world, &entity)
                    && entity.entity_view(world).has(crate::schema::CopiedStock),
                raw_stock_only: mark.is_some(),
                raw_stock_print: mark.as_ref().map(crate::stock_print::to_text),
                stock_material: model::is_stock(world, &entity)
                    .then(|| crate::stock_material::of_entity(world, &entity))
                    .flatten()
                    .map(super::StockMaterialWord),
                stock,
                tool,
                operation,
                setup,
                fixture,
                entry: super::program_entry_dto::collect(world, &entity),
                pattern: super::pattern_dto::collect(world, &entity),
                model_group: super::model_group_dto::collect(world, &entity),
                geometry: super::shared_geometry_dto::collect(world, &entity),
                sketch: super::sketch_dto::collect(world, &entity),
                flip: matches!(kind, Some(EntityKind::Wcs))
                    .then(|| crate::setup_wcs_flip::of_entity(world, &entity))
                    .filter(|f| f.iter().any(|v| *v))
                    .map(|[x, y, z]| super::WcsFlipDto { x, y, z }),
            }
        })
        .collect();
    let doc_work_offset = crate::setup::document_work_offset(world)
        .map(crate::project::work_offset_text);
    let base_version = super::part_in_spindle_wire::written_version(&entities);
    let version = if doc_work_offset.is_some() {
        base_version.max(super::file::DOC_WORK_OFFSET_PROJECT_VERSION)
    } else {
        base_version
    };
    ProjectFile {
        version,
        // Only an inch document states its units.
        units: match units::of(world) {
            Unit::Millimeters => None,
            Unit::Inches => Some("in".into()),
        },
        // The mute singleton (no path, no machine) omits the field -
        // the mm/units law again: only a loaded machine pays for
        // saying so, and an absent key is the mute state verbatim.
        machine: {
            let (path, m) = crate::machine::document_of(world);
            m.map(|machine| MachineDto { path, machine })
        },
        // The raw singleton, not the resolved one: a document where the
        // user never chose a setup writes no key, exactly like the mm
        // units and mute machine laws - and a name left dangling by a
        // deleted setup saves as it reads (the fallback is the law, not
        // a defect to hide).
        active_setup: crate::setup::stored_active(world),
        // The default post matches every pre-v23 document, so it
        // writes no key (the mute-machine law, worn in the post's clothes).
        // The default options write no key (issue #34, the post's law);
        // the #110 / #111 switches ride their own top-level keys below.
        post_options: {
            let o = crate::setup_post_options::document(world);
            let script = crate::setup_post_options::script_document(world).by_post;
            (o.threading != crate::schema::ThreadingOutput::default()
                || o.end_units != crate::schema::EndUnits::default()
                || o.between_setups != crate::schema::BetweenSetups::default()
                || o.wcs_rotation != crate::schema::WcsRotationOutput::default()
                || !script.is_empty())
            .then(|| PostOptionsDto {
                threading: match o.threading {
                    crate::schema::ThreadingOutput::G32Passes => None,
                    crate::schema::ThreadingOutput::G76Cycle => Some("g76".into()),
                },
                // #596: left modal (the default) writes no key.
                end_units: match o.end_units {
                    crate::schema::EndUnits::Leave => None,
                    crate::schema::EndUnits::Inch => Some("inch".into()),
                    crate::schema::EndUnits::Millimeters => Some("mm".into()),
                },
                // #1532: the default pause writes no key.
                between_setups: (o.between_setups != crate::schema::BetweenSetups::default())
                    .then(|| o.between_setups.word().to_owned()),
                // #760: the default bake writes no key.
                wcs_rotation: (o.wcs_rotation != crate::schema::WcsRotationOutput::default())
                    .then(|| o.wcs_rotation.word().to_owned()),
                script,
            })
        },
        post_source: super::post_source_dto::write(
            Some(&crate::posting::document_post_of(world)),
            crate::post_source::document(world),
        ),
        fixture_clearance_threshold: {
            let t = crate::fixture_clearance::stored_thresholds(world);
            (!t.is_empty()).then_some(t)
        },
        post: match crate::posting::document_post_of(world) {
            crate::schema::PostRef::Builtin => None,
            crate::schema::PostRef::Named(name) => Some(PostDto::Named(name)),
            crate::schema::PostRef::File(path) => Some(PostDto::File(path)),
        },
        // An unpinned ribbon writes no key (the theme's law, worn in
        // the pin's clothes - and the default is what every pre-M6.2
        // document is).
        pinned: crate::ribbon::pinned_of(world),
        // No stated material writes no key (the theme's law again).
        material: crate::cutting::material_of(world).map(|m| m.word().to_owned()),
        // Off writes no key (the material's law, #110).
        skip_stops: crate::setup_post_options::document(world).skip_stops,
        // One combined program writes no key (#111).
        per_op_files: crate::setup_post_options::document(world).per_op,
        // Nothing stated writes no key (#258).
        program: {
            let p = crate::posting::program_info(world);
            (p != crate::schema::ProgramInfo::default())
                .then_some(ProgramDto { number: p.number, comment: p.comment })
        },
        // Off writes no key (#616).
        smoothing: crate::setup_post_options::document(world).smoothing,
        // Off writes no key (#1386).
        explain: crate::setup_post_options::document(world).explain,
        // #3645: an empty table writes no key.
        components: crate::tool_assembly::components(world)
            .iter()
            .map(super::component_wire::component_to_dto)
            .collect(),
        work_offset: doc_work_offset,
        entities,
    }
}

/// Rebuild world content from a project file. Not a command: opening a
/// project replaces the document and clears the history (M1.2 wires that).
pub fn load(world: &World, path: &Path) -> Result<(), ProjectError> {
    load_noted(world, path).map(|_| ())
}

/// [`load`], returning the load notes ([`open_noted`]).
pub fn load_noted(world: &World, path: &Path) -> Result<Vec<String>, ProjectError> {
    let text = crate::data_dir::read_bounded_text(path, crate::data_dir::MAX_PROJECT_BYTES).inspect_err(|e| {
        tracing::warn!(file = %crate::logging::file_name(path), "project not opened: {e}");
    })?;
    match open_noted(world, &text) {
        Ok(notes) => {
            tracing::info!(file = %crate::logging::file_name(path), bytes = text.len(), "project opened");
            Ok(notes)
        }
        Err(e) => {
            tracing::warn!(file = %crate::logging::file_name(path), "project not opened: {e}");
            Err(e)
        }
    }
}

pub fn open(world: &World, text: &str) -> Result<(), ProjectError> {
    open_noted(world, text).map(|_| ())
}

/// [`open`], returning the load notes: what a migration changed that the
/// user should hear about (#342: dropped work offsets no setup posted).
/// Each note is logged as well.
pub fn open_noted(world: &World, text: &str) -> Result<Vec<String>, ProjectError> {
    let file: ProjectFile = serde_json::from_str(text).map_err(|e| corrupt(e.to_string()))?;
    apply_noted(world, file)
}

/// [`open_noted`] of a file already read (#7054: the document copy).
pub fn apply_noted(world: &World, file: ProjectFile) -> Result<Vec<String>, ProjectError> {
    let notes = check_and_apply(world, file)?;
    // #321: the carried-body cache is freed with the document it served.
    // A refused load did not replace that document (#7822), so the cache stays.
    crate::rest::clear_carried_cache(); crate::held_stock::clear(); crate::seat_check::forget();
    for n in &notes {
        tracing::warn!("project load note: {n}");
    }
    Ok(notes)
}
