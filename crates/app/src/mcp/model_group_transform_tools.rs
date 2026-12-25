//! MCP Move and Rotate tools for persistent model groups (#4987).
//!
//! Provenance: CamCraft's own MCP table over the app's atomic group
//! commands; no vendor tool or response format was copied.

use serde_json::{json, Map, Value};

use super::model_group_tools::find_group;
use super::setup_tools::{cmd_err, loc_view, obj, setup_or_active};
use super::tools::{req_str, Tool};
use crate::commands::{MoveModelGroup, RotateModelGroup};
use crate::script::fnum;
use crate::script::Env;

pub(super) const TOOLS: &[Tool] = &[
    Tool {
        name: "move_model_group",
        description: "Move every ordinary member of a persistent model group by one setup-frame axis distance in mm. The group may be named by stable key or display label. The active setup is used when setup is omitted. It uses one strict bounds plan and one undo step; all members are built and validated before any write. Hidden members move too, stock follows the same rules as move_model, duplicate stock ownership is refused, and fixture warnings are returned. Returns the group key and label, setup, pivot, axis, distance, exact member poses, following stock and warnings.",
        schema: s_move,
        run: move_model_group,
    },
    Tool {
        name: "rotate_model_group",
        description: "Rotate every ordinary member of a persistent model group about the centre of the members' combined bounds in one setup frame. Axis is x, y or z and degrees is the angle. The active setup is used when setup is omitted. It uses one strict bounds plan and one undo step; all members are built and validated before any write. Hidden members set the pivot and rotate too, stock follows the same rules as move_model, duplicate stock ownership is refused, and fixture warnings are returned. Returns the group key and label, setup, pivot, axis, angle, exact member poses, following stock and warnings.",
        schema: s_rotate,
        run: rotate_model_group,
    },
];

fn axis(args: &Map<String, Value>) -> Result<usize, String> {
    match req_str(args, "axis")? {
        "x" | "X" => Ok(0),
        "y" | "Y" => Ok(1),
        "z" | "Z" => Ok(2),
        other => Err(format!(
            "\"axis\" is \"x\", \"y\" or \"z\", not \"{other}\""
        )),
    }
}

fn number(args: &Map<String, Value>, key: &str) -> Result<f64, String> {
    args.get(key)
        .and_then(Value::as_f64)
        .filter(|value| value.is_finite())
        .ok_or_else(|| format!("\"{key}\" is required: a finite number"))
}

fn axis_name(axis: usize) -> &'static str {
    match axis {
        0 => "x",
        1 => "y",
        _ => "z",
    }
}

fn transform_output(
    command: &MoveModelGroup,
    axis: usize,
) -> Value {
    let plan = command.plan();
    let stock = command
        .following_stock_poses()
        .map(|(name, _, after)| member_view(name, after))
        .collect::<Vec<_>>();
    json!({
        "group": { "key": plan.key(), "label": plan.label() },
        "setup": plan.setup(),
        "pivot": [fnum(plan.pivot().x), fnum(plan.pivot().y), fnum(plan.pivot().z)],
        "axis": axis_name(axis),
        "distance": command.distance(),
        "members": command.member_poses().map(|(name, _, after)| member_view(name, after)).collect::<Vec<_>>(),
        "following_stock": stock,
        "stock": stock,
        "warnings": command.warnings().collect::<Vec<_>>()
    })
}

fn rotate_output(
    command: &RotateModelGroup,
    axis: usize,
) -> Value {
    let plan = command.plan();
    let stock = command
        .following_stock_poses()
        .map(|(name, _, after)| member_view(name, after))
        .collect::<Vec<_>>();
    json!({
        "group": { "key": plan.key(), "label": plan.label() },
        "setup": plan.setup(),
        "pivot": [fnum(plan.pivot().x), fnum(plan.pivot().y), fnum(plan.pivot().z)],
        "axis": axis_name(axis),
        "degrees": command.angle_rad().to_degrees(),
        "members": command.member_poses().map(|(name, _, after)| member_view(name, after)).collect::<Vec<_>>(),
        "following_stock": stock,
        "stock": stock,
        "warnings": command.warnings().collect::<Vec<_>>()
    })
}

fn member_view(name: &str, location: crate::schema::Location) -> Value {
    let mut view = loc_view(&location);
    view["name"] = json!(name);
    view
}

fn move_model_group(env: &mut Env, args: &Map<String, Value>) -> Result<Value, String> {
    let key = find_group(env, req_str(args, "name")?)?;
    let setup = setup_or_active(env, args)?;
    let axis = axis(args)?;
    let distance = number(args, "distance")?;
    let command =
        MoveModelGroup::new(env.session.world(), &key, setup.as_deref(), axis, distance).map_err(cmd_err)?;
    let output = transform_output(&command, axis);
    env.session.execute(command);
    Ok(output)
}

fn rotate_model_group(env: &mut Env, args: &Map<String, Value>) -> Result<Value, String> {
    let key = find_group(env, req_str(args, "name")?)?;
    let setup = setup_or_active(env, args)?;
    let axis = axis(args)?;
    let degrees = number(args, "degrees")?;
    let command =
        RotateModelGroup::new(env.session.world(), &key, setup.as_deref(), axis, degrees.to_radians())
            .map_err(cmd_err)?;
    let output = rotate_output(&command, axis);
    env.session.execute(command);
    Ok(output)
}

fn s_move() -> Value {
    obj(
        json!({
            "name": { "type": "string", "description": "The persistent group stable key or display label." },
            "setup": { "type": "string", "description": "A declared setup; omitted uses the active setup." },
            "axis": { "type": "string", "enum": ["x", "y", "z"], "description": "The setup-frame Move axis." },
            "distance": { "type": "number", "description": "The signed distance in mm; zero is refused." }
        }),
        &["name", "axis", "distance"],
    )
}

fn s_rotate() -> Value {
    obj(
        json!({
            "name": { "type": "string", "description": "The persistent group stable key or display label." },
            "setup": { "type": "string", "description": "A declared setup; omitted uses the active setup." },
            "axis": { "type": "string", "enum": ["x", "y", "z"], "description": "The setup-frame rotation axis." },
            "degrees": { "type": "number", "description": "The signed rotation angle in degrees; zero is refused." }
        }),
        &["name", "axis", "degrees"],
    )
}
