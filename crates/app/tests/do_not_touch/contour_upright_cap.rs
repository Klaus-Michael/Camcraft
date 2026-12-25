//! #4131: the stock cap stops a clipped Contour rapid only in a tilted frame.
//! Provenance: our own integration pin on `operation::generate`'s wiring of
//! `Approach::rapid_at_stock_cap`; no vendor material consulted.

use camcraft_app::world::new_world;
use camcraft_app::{model, operation, project};
use camcraft_app::cl::{MoveKind, Toolpath};
use super::do_not_touch_support::setup_plate_and_tower;
use serde_json::json;

/// The shared fixture's stock top (world Z): 24 mm over the plate's base.
const STOCK_TOP: f64 = 24.0;

/// Where each fed vertical descent starts: the down-rapid of a dive ends
/// there. A ramp leg moves in XY and is not one of these.
fn dive_starts(path: &Toolpath) -> Vec<f64> {
    path.moves
        .iter()
        .filter(|m| {
            m.kind != MoveKind::Rapid
                && m.to.z < m.from.z - 1e-6
                && (m.to.x - m.from.x).hypot(m.to.y - m.from.y) < 1e-9
        })
        .map(|m| m.from.z)
        .collect()
}

/// An upright frame (a zero tilt) is a frame like a tilted one, so the
/// stock top in that frame is set and stands above the entry top. The cap
/// flag must stay off there: the clipped dives keep the scalar stop over
/// the top of the cut, never a stop at the stock cap. Generation in the
/// tilted case sets the flag; this pins that an upright frame does not.
#[test]
fn upright_frame_clipped_contour_keeps_the_scalar_dive_stop_under_stock() {
    let (dir, mut c, _plate_top, tower_top_face, _edge, _vert) = setup_plate_and_tower("contour_upright_cap");
    c.ok("edit_tool", json!({ "name": "SteppedMill", "patch": { "flute_len": 25.0, "shank_len": 2.0 } }));
    // The tower stands over the +X wall ([38..50, -6..6]): the wall is clipped
    // there and the lead at a clipped start is refused.
    c.ok("move_model", json!({ "name": "tower", "position": [44.0, 0.0, 0.0] }));
    let top_z = 10.0;
    let op_name = c.ok("add_operation", json!({
        "kind": "2D Contour",
        "tool": "SteppedMill",
        "source": "plate",
        "params": {
            "stepdown": 5.0,
            "top_z": { "reference": "fixed", "offset": top_z },
            "bottom_z": { "reference": "fixed", "offset": 5.0 },
            "clearance_z": { "reference": "fixed", "offset": 45.0 },
            "retract_z": { "reference": "fixed", "offset": 35.0 },
            "tilt": { "a_deg": 0.0, "b_deg": 0.0, "origin": [0.0, 0.0, 0.0] }
        }
    }))["operation"].as_str().expect("op name").to_owned();
    c.ok("set_operation_do_not_touch", json!({
        "operation": op_name,
        "clearance": 1.0,
        "picks": [{ "model": "tower", "id": tower_top_face }]
    }));
    let saved = dir.join("upright_cap.camproj");
    c.ok("save_project", json!({ "path": saved.display().to_string() }));

    let w = new_world();
    project::load(&w, &saved).expect("load project");
    let ent = model::find_by_name(&w, &op_name).expect("op entity");
    let op = model::operation_of(&w, &ent).expect("op");
    let (path, _) = operation::generate(&w, &op, &op_name).expect("upright clipped contour");

    let starts = dive_starts(&path);
    assert!(!starts.is_empty(), "the clipped contour must dive somewhere; notes {:?}", path.notes);
    assert!(
        starts.iter().all(|z| *z < STOCK_TOP - 1e-6),
        "an upright frame keeps the scalar dive stop over the top of the cut ({top_z}), never one at the stock cap ({STOCK_TOP}); dive starts {starts:?}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}
