//! Load refusals that run before the first world write (#7822). Provenance:
//! our own design notes (a refused load leaves the caller's document as it was).

use super::*;

/// Refusals the land loop can still raise, run before `units::set` (#7822).
/// Checks that `validate_kind`, `read_all`, `wcs_one` and
/// `part_in_spindle_wire` already run stay there. These are the ones that
/// used to run only after the first world write. The land loop repeats
/// them; this pass is what keeps `Err` from changing the caller's world.
pub(super) fn refuse_before_land(entities: &[EntityDto]) -> Result<(), ProjectError> {
    for dto in entities {
        let kind = dto.kind.unwrap_or(EntityKind::Model);
        match kind {
            EntityKind::Stock => refuse_stock_mesh(dto)?,
            EntityKind::Operation => refuse_operation_record(dto)?,
            EntityKind::Setup => refuse_setup_record(dto)?,
            _ => {}
        }
    }
    Ok(())
}

fn refuse_stock_mesh(dto: &EntityDto) -> Result<(), ProjectError> {
    let Some(stock) = &dto.stock else {
        return Ok(());
    };
    let shape = stock.to_shape();
    if matches!(shape, StockShape::FromModel { .. }) {
        return Ok(());
    }
    if stock::stock_mesh(&shape).filter(|f| !f.is_empty()).is_none() {
        return Err(corrupt("stock mesh regeneration failed"));
    }
    Ok(())
}

fn refuse_operation_record(dto: &EntityDto) -> Result<(), ProjectError> {
    let Some(op) = &dto.operation else {
        return Ok(());
    };
    if let Some(f) = &op.failure {
        f.to_failure(&dto.name)?;
    }
    // #7729: the probe measurements imported from a controller log.
    if let Some(pr) = &op.probe_results {
        pr.to_results(&dto.name)?;
    }
    Ok(())
}

fn refuse_setup_record(dto: &EntityDto) -> Result<(), ProjectError> {
    let Some(sdto) = &dto.setup else {
        return Ok(());
    };
    let name = dto.name.as_str();
    if let Some(w) = sdto.work_offset.as_deref() {
        super::work_offset_pick(w).ok_or_else(|| {
            corrupt(format!("setup '{name}' picks unknown work offset {w:?}"))
        })?;
    }
    if let Some(a) = &sdto.part_alignment {
        a.to_location().ok_or_else(|| {
            corrupt(format!(
                "setup '{name}' holds the part at a placement that is not a rigid transform"
            ))
        })?;
    }
    if let Some(m) = &sdto.machine {
        m.to_def(name).map_err(corrupt)?;
    }
    if let Some(w) = sdto.stock_source.as_deref() {
        crate::setup_stock::StockSource::from_word(w).ok_or_else(|| {
            corrupt(format!(
                "setup '{name}' takes its stock from '{w}', which is no stock source"
            ))
        })?;
    }
    if let Some(o) = &sdto.post_options {
        o.to_options(name).map_err(corrupt)?;
    }
    if let Some(by_post) = &sdto.post_properties {
        let mut script = crate::schema::PostScriptOptions { by_post: by_post.clone() };
        script.normalize();
        crate::commands::post_script_options::validate_post_map(&script)
            .map_err(|e| corrupt(format!("setup '{name}': {e}")))?;
    }
    if let Some(why) = sdto.workholding_max_rpm.and_then(crate::setup_workholding::invalid) {
        return Err(corrupt(format!("setup '{name}': {why}")));
    }
    if let Some(why) = sdto.sheet_job.as_ref().and_then(crate::sheet_job::invalid) {
        return Err(corrupt(format!("setup '{name}': {why}")));
    }
    if let Some(why) = sdto.part_in_spindle.as_ref().and_then(crate::part_in_spindle::invalid) {
        return Err(corrupt(format!("setup '{name}': {why}")));
    }
    if let Some(why) = crate::setup_trunnion::invalid(sdto.trunnion_pivot, sdto.work_datum) {
        return Err(corrupt(format!("setup '{name}': {why}")));
    }
    if let Some(why) = crate::posting::swing_pivot::invalid(sdto.wcs_from_pivot) {
        return Err(corrupt(format!("setup '{name}': {why}")));
    }
    if matches!(sdto.wcs, WcsDto::Slots(_)) {
        return Err(corrupt(format!("setup '{name}' still lists work offset slots")));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::{EntityDto, FailureDto};

    fn entity(json: &str) -> EntityDto {
        serde_json::from_str(json).expect("entity json")
    }

    #[test]
    fn stock_mesh_refusal_pins_the_helper() {
        let dto = entity(
            r#"{"name":"S","translation":[0.0,0.0,0.0],"kind":"stock","stock":{"box":{"dx":0.0,"dy":10.0,"dz":10.0}}}"#,
        );
        let err = super::refuse_stock_mesh(&dto).expect_err("a degenerate box");
        assert!(err.to_string().contains("stock mesh"), "{err}");
    }

    #[test]
    fn failure_spot_refusal_pins_the_helper() {
        let mut dto = entity(
            r#"{"name":"Op","translation":[0.0,0.0,0.0],"kind":"operation","operation":{"tool":"T","src":"stock","params":{"face":{"stepover":3.0,"clearance_z":25.0,"cut_z":19.5,"feed":1200.0,"plunge_feed":300.0,"climb":true}}}}"#,
        );
        dto.operation.as_mut().expect("operation").failure = Some(FailureDto {
            stamp: 1,
            message: "broke".into(),
            at: Some([f64::NAN, 0.0, 0.0]),
            ahead: false,
            field: None,
        });
        let err = super::refuse_operation_record(&dto).expect_err("a non-finite spot");
        assert!(err.to_string().contains("failure spot"), "{err}");
    }

    #[test]
    fn part_in_spindle_refusal_pins_the_helper() {
        let mut dto = entity(
            r#"{"name":"Setup","translation":[0.0,0.0,0.0],"kind":"setup","setup":{"stock":"S"}}"#,
        );
        dto.setup.as_mut().expect("setup").part_in_spindle =
            Some(crate::part_in_spindle::PartInSpindle {
                holding: crate::part_in_spindle::Holding {
                    h_register: 0,
                    stick_out: 20.0,
                    collet_od: 25.0,
                },
                stations: Vec::new(),
            });
        let err = super::refuse_setup_record(&dto).expect_err("a bad holding");
        assert!(err.to_string().contains("length offset"), "{err}");
    }

    #[test]
    fn work_offset_slots_refusal_pins_the_helper() {
        let dto = entity(
            r#"{"name":"Setup","translation":[0.0,0.0,0.0],"kind":"setup","setup":{"stock":"S","wcs":["G54"]}}"#,
        );
        let err = super::refuse_setup_record(&dto).expect_err("legacy slots");
        assert!(err.to_string().contains("work offset slots"), "{err}");
    }
}
