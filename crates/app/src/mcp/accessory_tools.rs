//! The MCP built-in accessory tools (#789): place a generic workholding
//! accessory (parallels, a 1-2-3 block, a step block, a strap clamp, a
//! soft jaw, a rotary subplate - #821, a 3-jaw, 4-jaw or collet lathe
//! chuck - #1442; its grip direction and stepped jaws - #1468) into a
//! setup - at a pose, a chuck fitted on the stock, or parallels fitted
//! under the stock inside a built-in vise - and resize a placed one. Each is the
//! very undoable command the Fixtures page queues (`InsertAccessory`,
//! `SetAccessory`), one History step, so `undo` takes it back.
//!
//! #1511: a soft jaw from a stock preset id (`preset`) or from custom
//! sizes, with its bolt centres, screw and material; part 3: a nest cut
//! into it (`nest`: a bore, an outline, or a part's outline).
//!
//! Provenance: our own tool surface over this repo's accessory commands.

use super::setup_tools::{cmd_err, loc_view, obj, opt_nums, point, setup_or_active};
use super::tools::{Tool, req_str};
use crate::accessory::jaw::{self, JawMaterial};
use crate::accessory::nest::{self, Nest, NestShape};
use crate::accessory::{self, Accessory};
use crate::commands::{AccessoryPlacement, InsertAccessory, SetAccessory};
use crate::fixture;
use crate::geometry::IDENTITY_Q;
use crate::model;
use crate::schema::Location;
use crate::script::{Env, fnum};

use serde_json::{Map, Value, json};

pub(super) const TOOLS: &[Tool] = &[
    Tool { name: "add_accessory", description: "Place a built-in workholding accessory as a fixture of a setup (the active one by default): parallels (a pair), block (1-2-3 block), step_block, strap_clamp (strap, stud and heel block; the toe tip at the frame origin on the table, the strap running +X, its underside at clamp_height), soft_jaw or rotary_subplate (#821: the base plate a 4th axis is bolted to - generic default figures, enter your own; its frame's origin on the first pin bore at the underside, +X toward the second; it lands fixed, then goes on a fixture plate's dowel pair with place_on_plate, and its thickness - with every plate under it - raises the rotary's centerline for the index-swing check; its height over the machine table counts too, the larger winning, so one placed on a plate by position is never judged on its own thickness alone), three_jaw_chuck, four_jaw_chuck or collet_chuck (#1442: a lathe chuck - body, jaws or collet nose - its frame's z = 0 the face the work stands on, +Z the spindle axis out of it, the body below; it turns with the part, so the lathe holder law reads it as revolved steel; #1468: a jaw chuck's `grip` is outside - the jaws close on the work - or inside - they open into its bore, jaw_length running inward from the grip diameter; step_height with step_depth makes stepped jaws, the work sitting on the step). Either at a position/rotation of its frame (z = 0 its underside), or - a chuck only - fit_to_stock: the chuck closes on the setup's round stock (standing on a vertical axis) at its underside, the grip or collet bore set to the stock's diameter (stepped jaws: the stock on the step; an inside grip is refused - place it by position), or - parallels only - under_stock_in_vise: the parallels' height is set so the stock's top stands `above` mm over that built-in vise's jaws, and the vise drops to suit. Optional dimension overrides in mm. A soft_jaw also takes `preset` (a stock blank size by id; the sizes, bolt centres and screw come from the bundled preset file, converted to mm; an unknown id is refused with the ids that exist), or custom sizes through `dimensions`, with `bolt_centres` (mm), `screw` and `material` (aluminum or steel); these are recorded on the jaw. A soft_jaw also takes `nest`: a pocket cut down from the jaw's top, so a part with no flat land (a round part) sits in it; every collision law then reads the nest as empty space. One undoable step; nonsense dimensions are refused by name.", schema: s_add, run: add_accessory },
    Tool { name: "set_accessory", description: "Resize a placed built-in accessory: dimension overrides in mm (steps for a step block; grip - outside or inside - for a jaw chuck; bolt_centres, screw, material and nest - null removes it - for a soft jaw). The mesh is regenerated; one undoable step.", schema: s_set, run: set_accessory },
];

/// `a` with every dimension `args.dimensions` names (`steps` and `grip`
/// too) set.
fn with_dims(mut a: Accessory, args: &Map<String, Value>) -> Result<Accessory, String> {
    if let Some(d) = args.get("dimensions") {
        let d = d.as_object().ok_or("\"dimensions\" must be an object of mm lengths")?;
        for (k, v) in d {
            let v = v.as_f64().ok_or_else(|| format!("dimension \"{k}\" must be a number of mm"))?;
            a = a.with_dim(k, v)?;
        }
    }
    if let Some(s) = args.get("steps") {
        let n = s.as_u64().and_then(|n| u32::try_from(n).ok()).ok_or("\"steps\" must be a whole number")?;
        let kind = a.label();
        *a.steps_mut().ok_or_else(|| format!("a {kind} has no steps"))? = n;
    }
    if let Some(g) = args.get("grip").filter(|v| !v.is_null()) {
        a = a.with_grip(g.as_str().ok_or("\"grip\" must be \"outside\" or \"inside\"")?)?;
    }
    with_jaw(a, args)
}

/// `a` with the soft-jaw details `args` names set (`bolt_centres`, `screw`
/// - null clears one - and `material`); refused by name on another kind.
fn with_jaw(mut a: Accessory, args: &Map<String, Value>) -> Result<Accessory, String> {
    for key in ["bolt_centres", "screw", "material"] {
        let Some(v) = args.get(key) else { continue };
        let kind = a.label();
        let spec = a.jaw_spec_mut().ok_or_else(|| format!("\"{key}\" is for a soft_jaw, not a {kind}"))?;
        match (key, v) {
            ("material", Value::Null) => {}
            ("material", v) => {
                spec.material = JawMaterial::parse(v.as_str().ok_or("\"material\" must be \"aluminum\" or \"steel\"")?)?;
            }
            ("bolt_centres", Value::Null) => spec.bolt_centres = None,
            ("bolt_centres", v) => {
                spec.bolt_centres = Some(v.as_f64().ok_or("\"bolt_centres\" must be a number of mm, or null")?);
            }
            (_, Value::Null) => spec.screw = None,
            (_, v) => spec.screw = Some(v.as_str().ok_or("\"screw\" must be text, or null")?.to_owned()),
        }
    }
    Ok(a)
}

/// The fresh accessory of `kind`: its default, or - a soft jaw only - the
/// stock preset `args.preset` names.
fn fresh(kind: &str, args: &Map<String, Value>) -> Result<Accessory, String> {
    let default = Accessory::default_of(kind)
        .ok_or_else(|| format!("no built-in accessory '{kind}' (one of {})", accessory::KINDS.join(", ")))?;
    match args.get("preset").filter(|v| !v.is_null()) {
        None => Ok(default),
        Some(_) if default.jaw_spec().is_none() => {
            Err(format!("\"preset\" is for a soft_jaw, not a {}", default.label()))
        }
        Some(v) => {
            let id = v.as_str().ok_or("\"preset\" must be a soft jaw preset id")?;
            Ok(jaw::preset(id)?.jaw(JawMaterial::default()))
        }
    }
}

/// The nest keys `nest` takes.
const NEST_KEYS: [&str; 6] = ["diameter", "centre", "outline", "from_part", "depth", "clearance"];

/// `a` with the nest `args.nest` names set (null removes it). `at` is
/// where the jaw stands in setup `setup`, for a nest `from_part`.
fn with_nest(
    env: &Env,
    mut a: Accessory,
    args: &Map<String, Value>,
    setup: Option<&str>,
    at: Option<Location>,
) -> Result<Accessory, String> {
    let Some(v) = args.get("nest") else { return Ok(a) };
    let kind = a.label();
    let Accessory::SoftJaw { height, ref mut spec, .. } = a else {
        return Err(format!("\"nest\" is for a soft_jaw, not a {kind}"));
    };
    if v.is_null() {
        spec.nest = None;
        return Ok(a);
    }
    let o = v.as_object().ok_or("\"nest\" must be an object (diameter, outline or from_part, with depth), or null")?;
    if let Some(k) = o.keys().find(|k| !NEST_KEYS.contains(&k.as_str())) {
        return Err(format!("\"nest\" has no key \"{k}\" (one of {})", NEST_KEYS.join(", ")));
    }
    let num = |k: &str| o.get(k).filter(|v| !v.is_null()).map(|v| v.as_f64().ok_or(format!("nest \"{k}\" must be a number of mm")));
    let depth = num("depth").ok_or("\"nest\" needs depth: mm down from the jaw's top")??;
    let clearance = num("clearance").transpose()?.unwrap_or(0.0);
    let given: Vec<&str> = ["diameter", "outline", "from_part"].into_iter().filter(|k| o.contains_key(*k)).collect();
    if given.len() != 1 {
        return Err(format!("\"nest\" takes one of diameter, outline or from_part (got {})", given.len()));
    }
    if given[0] != "diameter" && o.contains_key("centre") {
        return Err("nest \"centre\" goes with a diameter".into());
    }
    let shape = match given[0] {
        "diameter" => {
            let diameter = num("diameter").transpose()?.ok_or("nest \"diameter\" must be a number of mm")?;
            let centre = match o.get("centre").filter(|v| !v.is_null()) {
                None => [0.0, 0.0],
                Some(c) => xy(c).ok_or("nest \"centre\" must be [x, y] mm in the jaw's frame")?,
            };
            NestShape::Circle { diameter, centre }
        }
        "outline" => {
            let pts = o["outline"].as_array().ok_or("nest \"outline\" must be a list of [x, y] points")?;
            let ring = pts.iter().map(xy).collect::<Option<Vec<_>>>().ok_or("nest \"outline\" must be a list of [x, y] points")?;
            NestShape::Outline { loops: vec![ring] }
        }
        _ => {
            let part = o["from_part"].as_str().ok_or("nest \"from_part\" must be a part's name")?;
            let at = at.ok_or("nest \"from_part\" needs the jaw placed at a position and rotation")?;
            nest::outline_from_part(env.session.world(), part, setup, at, height, depth)?
        }
    };
    spec.nest = Some(Nest { shape, depth, clearance });
    Ok(a)
}

/// An [x, y] pair of numbers.
fn xy(v: &Value) -> Option<[f64; 2]> {
    match v.as_array()?.as_slice() {
        [x, y] => Some([x.as_f64()?, y.as_f64()?]),
        _ => None,
    }
}

/// What a reply shows of a nest: an outline by its counts and box.
fn nest_view(n: &Nest) -> Value {
    let mut out = json!({ "depth": fnum(n.depth), "clearance": fnum(n.clearance) });
    match &n.shape {
        NestShape::Circle { diameter, centre } => {
            out["diameter"] = fnum(*diameter);
            out["centre"] = json!([fnum(centre[0]), fnum(centre[1])]);
        }
        NestShape::Outline { loops } => {
            let pts: Vec<[f64; 2]> = loops.iter().flatten().copied().collect();
            let fold = |k: usize, f: fn(f64, f64) -> f64, s: f64| pts.iter().fold(s, |m, p| f(m, p[k]));
            out["outline"] = json!({ "loops": loops.len(), "points": pts.len(),
                "min": [fnum(fold(0, f64::min, f64::INFINITY)), fnum(fold(1, f64::min, f64::INFINITY))],
                "max": [fnum(fold(0, f64::max, f64::NEG_INFINITY)), fnum(fold(1, f64::max, f64::NEG_INFINITY))] });
        }
    }
    out
}

fn view(a: &Accessory) -> Value {
    let mut out = Map::new();
    out.insert("kind".into(), json!(a.kind()));
    for (k, _, v) in a.dims() {
        out.insert(k.into(), json!(fnum(v)));
    }
    if let Accessory::StepBlock { steps, .. } = a {
        out.insert("steps".into(), json!(steps));
    }
    if let Some(g) = a.grip() {
        out.insert("grip".into(), json!(g.key()));
    }
    if let Some(spec) = a.jaw_spec() {
        out.insert("bolt_centres".into(), json!(spec.bolt_centres.map(fnum)));
        out.insert("screw".into(), json!(spec.screw));
        out.insert("material".into(), json!(spec.material.key()));
        out.insert("nest".into(), spec.nest.as_ref().map_or(Value::Null, nest_view));
    }
    Value::Object(out)
}

fn add_accessory(env: &mut Env, args: &Map<String, Value>) -> Result<Value, String> {
    let kind = req_str(args, "kind")?;
    let mut params = with_dims(fresh(kind, args)?, args)?;
    let target = setup_or_active(env, args)?;
    let on_stock = match args.get("fit_to_stock") {
        None | Some(Value::Null) => false,
        Some(v) => v.as_bool().ok_or("\"fit_to_stock\" must be true or false")?,
    };
    let placement = if on_stock {
        AccessoryPlacement::OnStock
    } else if let Some(v) = args.get("under_stock_in_vise").filter(|v| !v.is_null()) {
        let vise = v.as_str().ok_or("\"under_stock_in_vise\" must be a vise fixture's name")?.to_owned();
        let above = match args.get("above") {
            None | Some(Value::Null) => 0.25 * 25.4,
            Some(v) => v.as_f64().ok_or("\"above\" must be a number of mm")?,
        };
        AccessoryPlacement::UnderStockInVise { vise, above }
    } else {
        let pos = opt_nums::<3>(args, "position")?.unwrap_or([0.0; 3]);
        let rot = opt_nums::<4>(args, "rotation")?.unwrap_or(IDENTITY_Q);
        AccessoryPlacement::At(Location { pos: point(pos), rot })
    };
    let at = match &placement {
        AccessoryPlacement::At(loc) => Some(*loc),
        _ => None,
    };
    params = with_nest(env, params, args, target.as_deref(), at)?;
    let cmd = InsertAccessory::new(env.session.world(), &params, target.as_deref(), placement).map_err(cmd_err)?;
    let name = cmd.name().to_owned();
    let shown = cmd.params().map(view);
    let loc = cmd.location();
    env.session.execute(cmd);
    let mut out = loc_view(&loc);
    out["fixture"] = json!(name);
    out["setup"] = json!(target);
    out["accessory"] = json!(shown);
    Ok(out)
}

fn set_accessory(env: &mut Env, args: &Map<String, Value>) -> Result<Value, String> {
    let name = req_str(args, "name")?;
    let entity = model::find_by_name(env.session.world(), name);
    let def = entity.as_ref().and_then(|e| fixture::def_of(env.session.world(), e));
    let setup = def.as_ref().and_then(|d| d.setup.clone());
    let current = def.and_then(|d| d.accessory).ok_or_else(|| format!("'{name}' is not a built-in accessory"))?;
    let at = entity.and_then(|e| model::transform_of(env.session.world(), &e));
    let params = with_nest(env, with_dims(current, args)?, args, setup.as_deref(), at)?;
    let cmd = SetAccessory::new(env.session.world(), name, params).map_err(cmd_err)?;
    let shown = cmd.params().map(view);
    env.session.execute(cmd);
    Ok(json!({ "fixture": name, "accessory": shown }))
}

fn dims_schema() -> Value {
    json!({ "type": "object", "additionalProperties": { "type": "number" },
        "description": "Dimension overrides, mm. parallels: height, thickness, length, spacing. block: length, width, height. step_block: rise, run, width. strap_clamp: strap_length, strap_width, strap_thickness, stud_diameter, stud_height (above the strap), stud_offset (toe to stud centre), heel_length, clamp_height. soft_jaw: width (the jaw's length along the vise), height, thickness. rotary_subplate: length, width, thickness, bore_spacing, bore_x (first bore from the -X end), bore_y (bores from the -Y edge), bore_diameter. three_jaw_chuck, four_jaw_chuck: body_diameter, body_length, bore_diameter (through bore), grip_diameter (the work diameter the jaws close on), jaw_length (radial: outward from the grip, inward for an inside grip), jaw_width, jaw_height (above the face), step_height and step_depth (stepped jaws: the step the work sits on, its height over the face and its radial reach under the work; both 0 for plain jaws). collet_chuck: body_diameter, body_length, nose_diameter, nose_length, collet_bore." })
}

/// The soft-jaw detail properties, shared by both tools.
fn jaw_props(props: &mut Value) {
    props["bolt_centres"] = json!({ "type": ["number", "null"], "description": "soft_jaw: the distance between the two bolt holes' centres, mm (less than the width); null when it is not known." });
    props["screw"] = json!({ "type": ["string", "null"], "description": "soft_jaw: the mounting screw's size as text (for example \"1/2 in or M12\"); null when it is not known." });
    props["material"] = json!({ "type": "string", "enum": JawMaterial::KEYS, "description": "soft_jaw: aluminum (default) or steel." });
    props["nest"] = json!({ "type": ["object", "null"], "description": format!("soft_jaw: a nest (pocket) cut down from the jaw's top, in the jaw's own frame (x along the jaw, centred; y from the clamping face, y = 0, into the jaw; z up from its underside). One of: diameter (a bore, mm) with centre [x, y] (default [0, 0]; for a round part gripped between two facing jaws whose faces stand g apart, centre [0, -g/2] in each); outline (a closed list of [x, y] points); from_part (a part's name: its outline as the jaw's setup holds it, all its material between the nest floor and the jaw top seen from above, read where the jaw stands). With depth (mm down from the top, at most the height) and clearance (mm grown all round, default 0: the part touches the nest wall). A circle is drawn with its wall at most {} mm inside it (never less steel than the real jaw; within the contact tolerance). Every collision law reads the nest as empty space; a jaw that still overlaps the part outside it is a hit. null removes the nest.", nest::NEST_SAG) });
}

/// The `preset` property: the bundled ids, each with its sizes in inches.
fn preset_schema() -> Value {
    let all = jaw::presets().unwrap_or_default();
    let ids: Vec<&str> = all.iter().map(|p| p.id.as_str()).collect();
    // Inches to three places, trailing zeros dropped: 5.2, 0.75, 3.875.
    let inch = |v: f64| {
        let text = format!("{:.3}", crate::units::to_display(v, crate::units::Unit::Inches));
        text.trim_end_matches('0').trim_end_matches('.').to_owned()
    };
    let rows: Vec<String> = all
        .iter()
        .map(|p| {
            let holes = match (p.bolt_centres, &p.screw) {
                (Some(c), Some(s)) => format!(", bolt centres {} in, screw {s}", inch(c)),
                _ => ", bolt centres and screw not published".to_owned(),
            };
            format!("{} ({} vise: {} x {} x {} in{holes})", p.id, p.vise, inch(p.length), inch(p.height), inch(p.thickness))
        })
        .collect();
    json!({ "type": "string", "enum": ids, "description": format!("soft_jaw only: a stock soft-jaw blank size (length x height x thickness; the length is the jaw's width). The jaw takes the preset's sizes, bolt centres and screw, stored in mm; `dimensions`, `bolt_centres`, `screw` and `material` then override. Leave it out for a custom jaw. Presets: {}.", rows.join("; ")) })
}

fn s_add() -> Value {
    let mut props = json!({
            "kind": { "type": "string", "enum": accessory::KINDS, "description": "The accessory." },
            "preset": preset_schema(),
            "setup": { "type": "string", "description": "The declared setup it holds the part in; defaults to the active one." },
            "position": { "type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3,
                "description": "Where the accessory frame's origin goes [x, y, z] mm (default the origin)." },
            "rotation": { "type": "array", "items": {"type": "number"}, "minItems": 4, "maxItems": 4,
                "description": "Unit quaternion [x, y, z, w] (default none)." },
            "under_stock_in_vise": { "type": "string", "description": "Parallels only: a built-in vise's fixture name; fit the parallels under the stock in it (ignores position/rotation and the height)." },
            "fit_to_stock": { "type": "boolean", "description": "Lathe chucks only: close the chuck on the setup's round stock (ignores position/rotation and the grip or collet bore)." },
            "above": { "type": "number", "description": "With under_stock_in_vise: how far the stock's top stands over the jaws, mm (default 6.35)." },
            "steps": { "type": "integer", "minimum": 1, "description": "step_block: the step count." },
            "grip": { "type": "string", "enum": accessory::chuck::Grip::KEYS, "description": "three_jaw_chuck, four_jaw_chuck: outside (default; the jaws close on the work) or inside (they open into the work's bore; grip_diameter is that bore)." },
            "dimensions": dims_schema()
    });
    jaw_props(&mut props);
    obj(props, &["kind"])
}

fn s_set() -> Value {
    let mut props = json!({
            "name": { "type": "string", "description": "A built-in accessory fixture's name." },
            "steps": { "type": "integer", "minimum": 1, "description": "step_block: the step count." },
            "grip": { "type": "string", "enum": accessory::chuck::Grip::KEYS, "description": "three_jaw_chuck, four_jaw_chuck: outside (default; the jaws close on the work) or inside (they open into the work's bore; grip_diameter is that bore)." },
            "dimensions": dims_schema()
    });
    jaw_props(&mut props);
    obj(props, &["name"])
}
