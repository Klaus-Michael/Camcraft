//! The optional `kinematics.default.urdf` block of a `.mch` file (#3638):
//! the URDF file a machine model comes from, and the URDF joint that each
//! `.mch` axis letter drives. Pure data and named refusals; no URDF file
//! is opened here.
//!
//! Provenance: our own machine-file grammar (`assets/machines/AGENTS.md`,
//! research #2593). The joint, link and `rpy` words are those of the
//! public URDF XML specification (wiki.ros.org/urdf/XML).

use serde_json::{Map, Value};

use super::parse::mm_factor;

/// One `.mch` axis letter and the URDF joint that it drives.
#[derive(Clone, Debug, PartialEq)]
pub struct UrdfJointMap {
    /// The axis letter, in uppercase.
    pub axis: String,
    /// The URDF joint name.
    pub joint: String,
    /// `1.0` or `-1.0`: the joint moves with or against the axis.
    pub sign: f64,
    /// The joint value at axis zero: mm on a linear axis, degrees on a
    /// rotary axis.
    pub zero: f64,
}

/// Where the URDF root link is in machine coordinates.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct UrdfRootFrame {
    /// In mm.
    pub offset: [f64; 3],
    /// Roll, pitch and yaw, in degrees.
    pub rpy: [f64; 3],
}

/// The `kinematics.default.urdf` block as the file states it.
#[derive(Clone, Debug, PartialEq)]
pub struct UrdfSpec {
    /// The relative path of the URDF file.
    pub file: String,
    /// One entry for each driven axis, in the order of the axis letters.
    pub joints: Vec<UrdfJointMap>,
    pub root_frame: Option<UrdfRootFrame>,
    pub tool_link: Option<String>,
    pub table_link: Option<String>,
}

pub(super) type Refusals = Vec<(String, String)>;

const BLOCK: &str = "kinematics.default.urdf";

/// All named refusals of the `urdf` block of machine object `v`, as
/// `(key, rule)`. Empty for a file that states no block. The one source
/// for `parse_mch_tree` and the app's `validate_text`.
#[must_use]
pub fn urdf_refusals(v: &Value) -> Refusals {
    read(v).1
}

/// The named refusals for raw JSON and its parsed value. This includes
/// literal joint keys that `Value` cannot retain. Callers parse the JSON
/// first, so malformed JSON keeps each caller's existing diagnostic.
#[must_use]
pub fn urdf_text_refusals(text: &str, v: &Value) -> Refusals {
    read_text(text, v).1
}

fn read_text(text: &str, v: &Value) -> (Option<UrdfSpec>, Refusals) {
    let mut out = match super::urdf_keys::refusals(text) {
        Ok(out) => out,
        Err(error) => return (None, vec![("file".to_owned(), format!("not readable JSON ({error})"))]),
    };
    let (spec, refusals) = read(v);
    out.extend(refusals);
    (spec, out)
}

/// The block for `parse_mch_tree`: the first refusal is the error.
pub(super) fn parse_urdf(text: &str, v: &Value) -> Result<Option<UrdfSpec>, String> {
    let (spec, refusals) = read_text(text, v);
    match refusals.into_iter().next() {
        Some((key, rule)) => Err(format!("machine file: {key}: {rule}")),
        None => Ok(spec),
    }
}

/// Read the block. The spec is `Some` only when no rule refuses.
fn read(v: &Value) -> (Option<UrdfSpec>, Refusals) {
    let mut out = Refusals::new();
    let block = match v.pointer("/kinematics/default/urdf") {
        None | Some(Value::Null) => return (None, out),
        Some(Value::Object(block)) => block,
        Some(other) => {
            out.push((BLOCK.to_owned(), format!("{other} must be an object")));
            return (None, out);
        }
    };
    let keys = ["file", "joints", "root_frame", "tool_link", "table_link"];
    unknown_keys(BLOCK, block, &keys, &mut out);
    let mut parts = Vec::new();
    let mut bodies = Vec::new();
    driven(v.pointer("/kinematics/default/parts"), &mut parts, &mut bodies);
    for id in bodies {
        out.push((BLOCK.to_owned(), format!("part {id} states body: a file states urdf or a body for each part, not the two")));
    }
    // A bad unit is refused by `parse_mch` and `parse_mch_tree` (#8342); here it reads as mm.
    let f = mm_factor(v.pointer("/kinematics/default/units")).unwrap_or(1.0);
    let file = file(block.get("file"), &mut out);
    let joints = joints(block.get("joints"), &parts, f, &mut out);
    let root_frame = root_frame(block.get("root_frame"), f, &mut out);
    let tool_link = link("tool_link", block.get("tool_link"), &mut out);
    let table_link = link("table_link", block.get("table_link"), &mut out);
    if !out.is_empty() {
        return (None, out);
    }
    let spec = file.map(|file| UrdfSpec { file, joints, root_frame, tool_link, table_link });
    (spec, out)
}

fn unknown_keys(at: &str, object: &Map<String, Value>, known: &[&str], out: &mut Refusals) {
    for key in object.keys().filter(|k| !known.contains(&k.as_str())) {
        out.push((at.to_owned(), format!("unknown key \"{key}\" (the keys are {})", known.join(", "))));
    }
}

/// The driven axes of the part tree, as `(uppercase letter, rotary)`, by
/// the walk of `parse_mch`. `bodies` gets each part that states `body`.
fn driven(parts: Option<&Value>, axes: &mut Vec<(String, bool)>, bodies: &mut Vec<String>) {
    let Some(list) = parts.and_then(Value::as_array) else { return };
    for p in list {
        let ty = p.get("type").and_then(Value::as_str);
        let rotary = ty == Some("rotary");
        let name = p.get("name").and_then(Value::as_str).or_else(|| p.get("id").and_then(Value::as_str)).unwrap_or("");
        if (ty == Some("linear") || rotary) && !name.is_empty() {
            axes.push((name.to_uppercase(), rotary));
        }
        if p.get("body").is_some_and(|b| !b.is_null()) {
            bodies.push(p.get("id").and_then(Value::as_str).unwrap_or(name).to_owned());
        }
        driven(p.get("parts"), axes, bodies);
    }
}

fn file(v: Option<&Value>, out: &mut Refusals) -> Option<String> {
    let key = "urdf.file";
    let Some(path) = v.and_then(Value::as_str).filter(|s| !s.trim().is_empty()) else {
        out.push((key.to_owned(), "required - the relative path of the URDF file".to_owned()));
        return None;
    };
    let b = path.as_bytes();
    let drive = b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':';
    let rule = if path.contains('\0') {
        "must not contain a null byte".to_owned()
    } else if path.contains("://") {
        format!("\"{path}\" must be a relative file path, not a URL")
    } else if path.starts_with(['/', '\\']) || drive {
        format!("\"{path}\" must be a relative path, not an absolute path")
    } else {
        return Some(path.to_owned());
    };
    out.push((key.to_owned(), rule));
    None
}

fn joints(v: Option<&Value>, parts: &[(String, bool)], f: f64, out: &mut Refusals) -> Vec<UrdfJointMap> {
    let Some(map) = v.and_then(Value::as_object) else {
        out.push(("urdf.joints".to_owned(), "required - an object keyed by axis letter".to_owned()));
        return Vec::new();
    };
    let mut read: Vec<UrdfJointMap> = Vec::new();
    for (letter, entry) in map {
        let axis = letter.to_uppercase();
        let key = format!("urdf.joints {letter}");
        if read.iter().any(|j| j.axis == axis) {
            out.push((key, "is stated twice (a letter is read without its case)".to_owned()));
            continue;
        }
        let Some(rotary) = parts.iter().find(|(name, _)| *name == axis).map(|(_, rotary)| *rotary) else {
            out.push((key, "is not a driven axis of kinematics.default.parts".to_owned()));
            continue;
        };
        match joint(entry, if rotary { 1.0 } else { f }) {
            Ok((name, sign, zero)) => {
                if let Some(other) = read.iter().find(|j| j.joint == name) {
                    out.push((key, format!("joint \"{name}\" is also the joint of axis {}", other.axis)));
                }
                read.push(UrdfJointMap { axis, joint: name, sign, zero });
            }
            Err(rule) => out.push((key, rule)),
        }
    }
    for (name, _) in parts {
        if !map.keys().any(|letter| letter.to_uppercase() == *name) {
            out.push(("urdf.joints".to_owned(), format!("axis {name} of kinematics.default.parts has no joint")));
        }
    }
    read.sort_by(|a, b| a.axis.cmp(&b.axis));
    read
}

/// One joint entry: a name, or `{ joint, sign, zero }`. `f` scales `zero`.
fn joint(entry: &Value, f: f64) -> Result<(String, f64, f64), String> {
    let name = |v: Option<&Value>| v.and_then(Value::as_str).filter(|s| !s.trim().is_empty()).map(str::to_owned);
    let object = match entry {
        Value::String(_) => {
            return name(Some(entry)).map(|n| (n, 1.0, 0.0)).ok_or_else(|| "joint must be a name that is not empty".to_owned());
        }
        Value::Object(object) => object,
        other => return Err(format!("{other} must be a joint name or {{ joint, sign, zero }}")),
    };
    let known = ["joint", "sign", "zero"];
    if let Some(key) = object.keys().find(|k| !known.contains(&k.as_str())) {
        return Err(format!("unknown key \"{key}\" (the keys are {})", known.join(", ")));
    }
    let joint = name(object.get("joint")).ok_or_else(|| "joint must be a name that is not empty".to_owned())?;
    let sign = match object.get("sign") {
        None => 1.0,
        Some(v) => v.as_f64().filter(|s| *s == 1.0 || *s == -1.0).ok_or_else(|| format!("sign {v} must be 1 or -1"))?,
    };
    let zero = match object.get("zero") {
        None => 0.0,
        Some(v) => v.as_f64().filter(|z| z.is_finite()).ok_or_else(|| format!("zero {v} must be a finite number"))? * f,
    };
    if !zero.is_finite() {
        return Err("zero is not finite after conversion to mm".to_owned());
    }
    Ok((joint, sign, zero))
}

fn root_frame(v: Option<&Value>, f: f64, out: &mut Refusals) -> Option<UrdfRootFrame> {
    let key = "urdf.root_frame";
    let object = match v {
        None | Some(Value::Null) => return None,
        Some(Value::Object(object)) => object,
        Some(other) => {
            out.push((key.to_owned(), format!("{other} must be an object {{ offset, rpy }}")));
            return None;
        }
    };
    unknown_keys(key, object, &["offset", "rpy"], out);
    let offset = vec3("urdf.root_frame.offset", object.get("offset"), f, out);
    let rpy = vec3("urdf.root_frame.rpy", object.get("rpy"), 1.0, out);
    Some(UrdfRootFrame { offset: offset?, rpy: rpy? })
}

/// Three finite numbers times `f`; an unstated vector is zero.
fn vec3(key: &str, v: Option<&Value>, f: f64, out: &mut Refusals) -> Option<[f64; 3]> {
    let Some(v) = v else { return Some([0.0; 3]) };
    let num = |i: usize| v.get(i).and_then(Value::as_f64).filter(|x| x.is_finite());
    let three = v.as_array().is_some_and(|a| a.len() == 3);
    let (true, Some(x), Some(y), Some(z)) = (three, num(0), num(1), num(2)) else {
        out.push((key.to_owned(), format!("{v} must be three finite numbers")));
        return None;
    };
    let scaled = [x * f, y * f, z * f];
    if !scaled.iter().all(|n| n.is_finite()) {
        out.push((key.to_owned(), "is not finite after conversion to mm".to_owned()));
        return None;
    }
    Some(scaled)
}

fn link(word: &str, v: Option<&Value>, out: &mut Refusals) -> Option<String> {
    match v {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) if !s.trim().is_empty() => Some(s.clone()),
        Some(other) => {
            out.push((format!("urdf.{word}"), format!("{other} must be a link name that is not empty")));
            None
        }
    }
}
