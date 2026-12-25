//! #6888 review: the page wiring of every Auto row. The walk retypes the
//! draft through each kind of the registry and opens each tab the kind
//! has, as `every_operation_page_tab_names_every_input` does, and records
//! each `auto_opt` row a frame draws with the seed its page handed it.
//! For a correct operation no Auto toggle may be locked, and each row
//! must ask the law for its own kind and for the field its label names -
//! a law list that leaves out a kind the page draws, or a page that asks
//! for the wrong field, fails here.
//! Provenance: our own wiring pin over the property pages.

use camcraft_app::operation::{AutoField, KindInfo, OpType};

use crate::egui_app::layout::auto_probe;

/// The field a row label names, for kind `kind`. A label not in this
/// table fails the walk: a new Auto row adds itself here.
fn field_of_label(label: &str, kind: OpType) -> Option<AutoField> {
    let f = match label {
        "Stepover" => AutoField::Stepover,
        "Steep stepover" => AutoField::SteepStepover,
        "Minimum step" => AutoField::MinStep,
        "Stepdown" => AutoField::Stepdown,
        // #7470's row, on the law since #6888: its own field, its own 1.0 mm.
        "Stepdown (radial)" => AutoField::RotaryRadialStepdown,
        "Chord tolerance" => AutoField::ChordTolerance,
        "Reference ball" => AutoField::ReferenceBall,
        "Fill openings" => AutoField::FillOpenings,
        "Holder tilt" => AutoField::HolderTilt,
        "Loop width" if kind == OpType::TrochoidalSlot => AutoField::SlotLoopWidth,
        "Loop width" => AutoField::LoopWidth,
        "Return feed" => AutoField::ReturnFeed,
        "Boundary feed" => AutoField::BoundaryFeed,
        "Break-through" => AutoField::BreakThrough,
        "Kerf width" => AutoField::Kerf,
        "Cut feed" => AutoField::CutFeed,
        "Pierce height" => AutoField::PierceHeight,
        "Cut height" => AutoField::CutHeight,
        "Pierce delay" => AutoField::PierceDelay,
        "Retract feed" => AutoField::RetractFeed,
        "Pre-positioning feed" => AutoField::PrepositionFeed,
        "Layer step" => AutoField::SinkerLayer,
        "Measured wear" => AutoField::SinkerWear,
        "Measured over" => AutoField::SinkerWearOver,
        l if l.starts_with("Override ") && l.ends_with(" lead-in length") => AutoField::LeadIn,
        l if l.starts_with("Override ") && l.ends_with(" lead-out length") => AutoField::LeadOut,
        _ => return None,
    };
    Some(f)
}

#[test]
fn every_auto_row_asks_the_law_for_its_own_kind_and_field_and_is_live() {
    let mut harness = crate::egui_app::tests::shell_harness();
    harness.run();
    let secs = crate::egui_app::op_tabs::SECTIONS;
    let mut bad: Vec<String> = Vec::new();
    let mut seen: Vec<(OpType, AutoField)> = Vec::new();
    for (ki, k) in KindInfo::ALL.iter().enumerate() {
        let cur = harness.state().state.op_ui.params.clone();
        let retyped = crate::operations::retype(&cur, ki);
        let kind = retyped.kind();
        harness.state_mut().state.op_ui.params = retyped;
        if crate::op_groups::plan_b(kind) {
            for (sec, _) in crate::egui_app::op_page::GROUPS {
                harness.state_mut().state.op_groups.set_open(kind, sec, true);
            }
        }
        for (si, sname) in secs.iter().enumerate() {
            if !crate::egui_app::op_tabs::has_section(kind, si) {
                continue;
            }
            harness.state_mut().state.op_tab = si;
            harness.run();
            auto_probe::start();
            harness.run();
            for (label, seed) in auto_probe::take() {
                let at = format!("{} / {sname} / {label}", k.label);
                if let Some(why) = seed.refusal() {
                    bad.push(format!("{at}: toggle locked: {why}"));
                }
                if seed.kind() != kind {
                    bad.push(format!("{at}: asks the law for {:?}", seed.kind()));
                }
                match field_of_label(&label, kind) {
                    Some(want) if want == seed.field() => {}
                    Some(want) => bad.push(format!("{at}: asks for {:?}, the row is {want:?}", seed.field())),
                    None => bad.push(format!("{at}: a row label this pin does not know")),
                }
                if !seen.contains(&(kind, seed.field())) {
                    seen.push((kind, seed.field()));
                }
            }
        }
    }
    bad.sort();
    bad.dedup();
    assert!(bad.is_empty(), "{} Auto rows are miswired or locked:\n{}", bad.len(), bad.join("\n"));
    // The walk reaches the rows of the review's findings, and every field
    // the law has, except the lead overrides (the drafts state none).
    for must in [
        (OpType::Contour5D, AutoField::ChordTolerance),
        (OpType::RotaryParallel, AutoField::RotaryRadialStepdown),
        (OpType::PlasmaProfile, AutoField::CutFeed),
        (OpType::PlasmaProfile, AutoField::PierceDelay),
        (OpType::PlasmaProfile, AutoField::Kerf),
        (OpType::LaserProfile, AutoField::Kerf),
        (OpType::WaterjetProfile, AutoField::Kerf),
    ] {
        assert!(seen.contains(&must), "the walk never drew {must:?}; it drew {seen:?}");
    }
    assert!(seen.len() >= 30, "the walk reached only {} Auto rows: {seen:?}", seen.len());
}
