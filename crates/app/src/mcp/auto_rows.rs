//! The Auto seed of each optional number field of an operation kind, for
//! `list_operation_types` (#6888): the figure the property page puts in the
//! box when the user turns Auto off. Published from the same law the pages
//! read (`operation::auto_seed`), so an agent states the number the GUI
//! would, and neither surface keeps a copy of its own.
//!
//! A row whose seed derives from a number the operation does not state
//! carries a null `auto` and the refusal in `auto_note`, never a stand-in.
//!
//! Provenance: our own view over this repo's operation seed law.

use serde_json::{json, Value};

use crate::operation::{AutoField, OpType, SeedInputs, auto_seed};

/// The field a catalog row of kind `ty` names, where the seed law owns it.
fn field_of(name: &str, ty: OpType) -> Option<AutoField> {
    let all = [
        AutoField::Stepover,
        AutoField::SteepStepover,
        AutoField::MinStep,
        AutoField::Stepdown,
        AutoField::RotaryRadialStepdown,
        AutoField::ChordTolerance,
        AutoField::ReferenceBall,
        AutoField::FillOpenings,
        AutoField::HolderTilt,
        AutoField::LoopWidth,
        AutoField::SlotLoopWidth,
        AutoField::ReturnFeed,
        AutoField::BoundaryFeed,
        AutoField::BreakThrough,
        AutoField::Kerf,
        AutoField::CutFeed,
        AutoField::PierceHeight,
        AutoField::CutHeight,
        AutoField::PierceDelay,
        AutoField::RetractFeed,
        AutoField::PrepositionFeed,
        AutoField::SinkerLayer,
        AutoField::SinkerWear,
        AutoField::SinkerWearOver,
        AutoField::LeadIn,
        AutoField::LeadOut,
    ];
    all.into_iter().find(|f| f.row() == name && f.on(ty))
}

/// Adds `"auto"` (and, where the seed has none, `"auto_note"`) to each row
/// of kind `ty` that the seed law owns and that is off until it is stated.
/// `index` is the kind's place in `KindInfo::ALL`: its own draft supplies
/// the numbers the seed derives from.
pub(super) fn annotate(index: usize, ty: OpType, rows: &mut [Value]) {
    let draft = crate::mcp::edit::seed(index);
    let inputs = SeedInputs::of_params(&draft);
    for row in rows.iter_mut() {
        let Some(field) = row
            .get("name")
            .and_then(Value::as_str)
            .and_then(|n| field_of(n, ty))
        else {
            continue;
        };
        // A required number is never Auto: its seed would be a fiction.
        if !row.get("default").is_some_and(Value::is_null) {
            continue;
        }
        match auto_seed(ty, field, inputs).number() {
            Ok(number) => {
                row["auto"] = json!(number);
            }
            Err(why) => {
                row["auto"] = Value::Null;
                row["auto_note"] = json!(why.to_string());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::operation::KindInfo;
    use serde_json::{json, Value};

    /// The rows that `list_operation_types` builds for one kind, before the
    /// annotations: the wide name, the type, and the default, then the
    /// traced optional fields that the defaults omit.
    fn rows_of(index: usize) -> (OpType, Vec<Value>) {
        let params = crate::mcp::edit::seed(index);
        let ty = params.kind();
        let (key, defaults) = match crate::project::params_to_json(&params) {
            Value::Object(m) => m.into_iter().next().unwrap_or((String::new(), Value::Null)),
            _ => (String::new(), Value::Null),
        };
        let mut fields: Vec<Value> = defaults
            .as_object()
            .map(|m| {
                m.iter()
                    .map(|(n, v)| json!({ "name": n, "type": "any", "default": v }))
                    .collect()
            })
            .unwrap_or_default();
        crate::mcp::kind_fields::complete(&key, &defaults, &mut fields);
        (ty, fields)
    }

    #[test]
    fn the_catalog_publishes_the_law_s_own_seed_for_each_kind() {
        // #6888: the parity pin. For every kind, each row the catalog marks
        // off-till-stated carries the number the seed law answers for that
        // kind - so the MCP figure and the page's figure are one call. A
        // copy of a number in this layer, or a law that moves without the
        // catalog, fails here.
        let mut annotated = 0;
        for (index, k) in KindInfo::ALL.iter().enumerate() {
            let (ty, mut rows) = rows_of(index);
            assert_eq!(ty, k.ty, "the draft and the registry disagree");
            annotate(index, ty, &mut rows);
            let draft = crate::mcp::edit::seed(index);
            let inputs = SeedInputs::of_params(&draft);
            for row in &rows {
                let Some(name) = row["name"].as_str() else { continue };
                let Some(value) = row.get("auto") else { continue };
                let Some(field) = field_of(name, ty) else {
                    panic!("no field of {ty:?} answers to the row {name}")
                };
                assert!(field.on(ty), "{ty:?} publishes {} for a field it has not", name);
                match auto_seed(ty, field, inputs).number() {
                    Ok(want) => {
                        assert_eq!(value.as_f64(), Some(want), "{ty:?} {name}");
                        annotated += 1;
                    }
                    Err(why) => {
                        assert!(value.is_null(), "{ty:?} {name} published {value}");
                        assert_eq!(row["auto_note"], json!(why.to_string()), "{ty:?} {name}");
                    }
                }
            }
        }
        assert!(annotated >= 12, "only {annotated} seeds reached the catalog");
    }

    #[test]
    fn the_boundary_feed_publishes_the_operations_own_feed() {
        // #5591 x #6888: the 3D Finish boundary pass's feed row seeds from
        // the operation's own feed, so `SeedInputs::of_params` must state it
        // for that kind - a draft that stays silent would publish a null
        // `auto` and claim the operation states no such number.
        let index = KindInfo::ALL
            .iter()
            .position(|k| k.ty == OpType::Finish3D)
            .unwrap_or(0);
        let (ty, mut rows) = rows_of(index);
        assert_eq!(ty, OpType::Finish3D);
        annotate(index, ty, &mut rows);
        let draft = crate::mcp::edit::seed(index);
        let own_feed = match &draft {
            crate::operation::OpParams::Finish3D { feed, .. } => *feed,
            _ => 0.0,
        };
        assert!(own_feed > 0.0, "the 3D Finish draft states no feed");
        let row = rows
            .iter()
            .find(|r| r["name"] == "boundary_feed")
            .cloned()
            .unwrap_or(Value::Null);
        assert_eq!(row["auto"].as_f64(), Some(own_feed), "{row}");
        assert!(row.get("auto_note").is_none(), "a stated feed needs no note: {row}");
    }

    #[test]
    fn the_return_feed_publishes_the_operations_own_feed() {
        // #8775: the 2D Adaptive return feed row seeds from the operation's
        // own feed, so `list_operation_types` must publish that feed on
        // `return_feed` with no `auto_note`.
        let mut env = crate::script::Env::fresh();
        let mut args = serde_json::Map::new();
        args.insert("kind".into(), json!("adaptive2_d"));
        let res = crate::mcp::job::list_operation_types(&mut env, &args)
            .unwrap_or_else(|e| panic!("list_operation_types failed: {e}"));
        let fields = res["kinds"][0]["fields"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let feed_row = fields
            .iter()
            .find(|r| r["name"] == "feed")
            .cloned()
            .unwrap_or(Value::Null);
        let own_feed = feed_row["default"].as_f64().unwrap_or(0.0);
        assert!(own_feed > 0.0, "the 2D Adaptive draft states no feed: {feed_row}");
        let row = fields
            .iter()
            .find(|r| r["name"] == "return_feed")
            .cloned()
            .unwrap_or(Value::Null);
        assert_eq!(row["auto"].as_f64(), Some(own_feed), "{row}");
        assert!(row.get("auto_note").is_none(), "a stated feed needs no note: {row}");
    }

    #[test]
    fn the_plasma_kind_publishes_the_table_s_numbers_and_its_kerf() {
        // #6888: the sheet family on the MCP surface: the table's four
        // stated numbers, and the stated kerf (no tool needed).
        let index = KindInfo::ALL
            .iter()
            .position(|k| k.ty == OpType::PlasmaProfile)
            .unwrap_or(0);
        let (ty, mut rows) = rows_of(index);
        annotate(index, ty, &mut rows);
        let by = |name: &str| {
            rows.iter()
                .find(|r| r["name"] == name)
                .cloned()
                .unwrap_or(Value::Null)
        };
        assert_eq!(by("feed")["auto"].as_f64(), Some(2500.0));
        assert_eq!(by("pierce_height")["auto"].as_f64(), Some(3.8));
        assert_eq!(by("cut_height")["auto"].as_f64(), Some(1.5));
        assert_eq!(by("pierce_delay")["auto"].as_f64(), Some(0.5));
        // No tool is mounted in the draft, and the kerf still publishes the
        // stated 1.5 mm: the seed is not the head's diameter.
        assert_eq!(by("kerf")["auto"].as_f64(), Some(1.5));
    }

    #[test]
    fn the_5_axis_contour_publishes_its_chord_tolerance() {
        // #6888 review: Contour5D draws the Chord tolerance row, so the
        // catalog carries its seed (a quarter of the draft's cusp height).
        let index = KindInfo::ALL
            .iter()
            .position(|k| k.ty == OpType::Contour5D)
            .unwrap_or(0);
        let (ty, mut rows) = rows_of(index);
        assert_eq!(ty, OpType::Contour5D);
        annotate(index, ty, &mut rows);
        let row = rows.iter().find(|r| r["name"] == "chord_tolerance").cloned().unwrap_or(Value::Null);
        let draft = crate::mcp::edit::seed(index);
        let want = SeedInputs::of_params(&draft).tolerance.map(|t| t * 0.25);
        assert!(want.is_some_and(|w| w > 0.0), "the draft states no cusp height");
        assert_eq!(row["auto"].as_f64(), want, "{row}");
    }
}
