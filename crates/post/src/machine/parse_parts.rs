//! Kinematics-tree and tool-station reading for `.mch` machine files.
//!
//! Provenance: split out of `parse` along the kinematics-parts seam;
//! specs from our machine-file grammar and RS-274/ISO 6983 axis lettering.

use super::def::{AxisLimits, Coolant, LiveToolCodes, Machine};
use super::direction::AxisDirection;
use super::parse::{rate, scale};

/// Walk a part list collecting every `"type": "linear"` and (since
/// M3.3 stage C) `"type": "rotary"` part by name, depth-first (the
/// standard shape nests Y inside X inside Z - the chain is the
/// kinematics, but the limit table is flat; a rotary trunnion hangs
/// off the table the same way). The flag says which kind of motion
/// the part states, not a letter the reader has to stereotype.
fn collect_axes(
    parts: Option<&serde_json::Value>,
    parent_rotary: Option<&str>,
    out: &mut Vec<(String, serde_json::Value, bool, Option<String>)>,
) {
    let Some(arr) = parts.and_then(|p| p.as_array()) else {
        return;
    };
    for p in arr {
        let ty = p.get("type").and_then(|t| t.as_str());
        let rotary = ty == Some("rotary");
        let name = p
            .get("name")
            .and_then(|n| n.as_str())
            .or_else(|| p.get("id").and_then(|n| n.as_str()))
            .unwrap_or("")
            .to_owned();
        let next_parent = if rotary && !name.is_empty() {
            Some(name.as_str())
        } else {
            parent_rotary
        };
        if (ty == Some("linear") || rotary) && !name.is_empty() {
            out.push((
                name.clone(),
                p.clone(),
                rotary,
                parent_rotary.map(str::to_owned),
            ));
        }
        collect_axes(p.get("parts"), next_parent, out);
    }
}

/// `tool_station.live_tool` (issue #33): the four builder words, all
/// non-empty strings, or None (a partial set states nothing usable).
fn parse_live_tool(v: Option<&serde_json::Value>) -> Option<LiveToolCodes> {
    let v = v?;
    let word = |k: &str| {
        v.get(k)
            .and_then(|w| w.as_str())
            .map(str::trim)
            .filter(|w| !w.is_empty())
            .map(str::to_owned)
    };
    Some(LiveToolCodes {
        c_axis_on: word("c_axis_on")?,
        c_axis_off: word("c_axis_off")?,
        spindle_on: word("spindle_on")?,
        spindle_off: word("spindle_off")?,
    })
}

/// The coolants a tool station states, in either shape the grammar
/// takes: bare name strings (a named option, no code - posts
/// nothing), or `{name, mCode}` objects. The code may itself be a
/// string ("M8") or a bare number (8), normalized to the word form.
pub(super) fn parse_coolants(v: Option<&serde_json::Value>) -> Vec<Coolant> {
    let Some(arr) = v.and_then(|a| a.as_array()) else {
        return Vec::new();
    };
    arr.iter()
        .filter_map(|e| {
            if let Some(name) = e.as_str() {
                return Some(Coolant {
                    name: name.to_owned(),
                    m_code: String::new(),
                });
            }
            let name = e.get("name").and_then(|n| n.as_str()).unwrap_or("");
            let code = match e.get("mCode").or_else(|| e.get("mcode")) {
                Some(serde_json::Value::String(s)) => s.clone(),
                Some(serde_json::Value::Number(n)) => format!("M{n}"),
                _ => String::new(),
            };
            (!name.is_empty()).then_some(Coolant {
                name: name.to_owned(),
                m_code: code,
            })
        })
        .collect()
}

/// How many `type: "head"` parts anywhere in the tree state a
/// spindle (M5.3 C). The limit numbers still read the first match
/// (`find_type`) - this is the inventory for the handoff
/// check, so it counts them all.
fn count_spindles(parts: Option<&serde_json::Value>) -> usize {
    let Some(arr) = parts.and_then(|p| p.as_array()) else {
        return 0;
    };
    arr.iter()
        .map(|p| {
            usize::from(
                p.get("type").and_then(|t| t.as_str()) == Some("head")
                    && p.get("spindle").is_some_and(|s| !s.is_null()),
            ) + count_spindles(p.get("parts"))
        })
        .sum()
}

/// The spindle's speed ranges (#170): `[{ "min_speed", "max_speed" }]`,
/// rpm. An entry missing either bound, or with them out of order, is
/// dropped - a range the file cannot state whole names nothing.
fn parse_ranges(v: Option<&serde_json::Value>) -> Vec<(f64, f64)> {
    let Some(arr) = v.and_then(|a| a.as_array()) else {
        return Vec::new();
    };
    arr.iter()
        .filter_map(|r| {
            let lo = rate(r.get("min_speed"))?;
            let hi = rate(r.get("max_speed"))?;
            (lo < hi).then_some((lo, hi))
        })
        .collect()
}

/// A changer length on the tool station (`change_drop`, `change_reach`):
/// absent or null states nothing; a number of 0 or more is a length in
/// the file's unit (scaled by `f` to mm); anything else refuses the file
/// by name - a garbled safety figure never reads as unstated.
fn changer_length(ts: Option<&serde_json::Value>, key: &str, f: f64) -> Result<Option<f64>, String> {
    match ts.and_then(|t| t.get(key)) {
        None | Some(serde_json::Value::Null) => Ok(None),
        Some(v) => match v.as_f64().map(|x| x * f) {
            Some(x) if x.is_finite() && x >= 0.0 => Ok(Some(x)),
            _ => Err(format!("machine file: tool_station.{key} must be a length of 0 or more, not {v}")),
        },
    }
}

/// First part anywhere in the tree with the given `type`, depth-first.
pub(super) fn find_type<'a>(parts: &'a serde_json::Value, ty: &str) -> Option<&'a serde_json::Value> {
    let arr = parts.as_array()?;
    for p in arr {
        if p.get("type").and_then(|t| t.as_str()) == Some(ty) {
            return Some(p);
        }
        // #785: a leaf part (no `parts`, e.g. a 4th-axis rotary listed
        // before the head) is passed over, never the end of the search -
        // a `?` here lost the head, and every spindle and coolant figure
        // with it, for any file with a leaf ahead of its head.
        if let Some(hit) = p.get("parts").and_then(|c| find_type(c, ty)) {
            return Some(hit);
        }
    }
    None
}

/// Read the head, spindle, tool station, coolants, and axis limits from `kinematics.default.parts`.
pub(super) fn read(
    v: &serde_json::Value,
    parts: &serde_json::Value,
    f: f64,
    m: &mut Machine,
) -> Result<(), String> {
    if let Some(head) = find_type(parts, "head") {
        let sp = head.get("spindle");
        m.spindle_min = rate(sp.and_then(|s| s.get("min_speed")));
        m.spindle_max = rate(sp.and_then(|s| s.get("max_speed")));
        m.spindle_power = rate(sp.and_then(|s| s.get("power")));
        m.spindle_ranges = parse_ranges(sp.and_then(|s| s.get("ranges")));
        // #786: a stated capability gates G84, so a word the reader
        // cannot read refuses the file - never a silent "not limited".
        m.rigid_tapping = match sp.and_then(|s| s.get("rigid_tapping")) {
            None | Some(serde_json::Value::Null) => None,
            Some(serde_json::Value::Bool(b)) => Some(*b),
            Some(x) => {
                return Err(format!(
                    "machine file: spindle.rigid_tapping must be true or false, not {x}"
                ));
            }
        };
        m.spindle_orientation = super::judge::stated_orientation(sp)?; // #1445
        m.fine_bore_shift = super::judge::stated_fine_bore_shift(sp)?; // #2886
        m.spindle_direction_output = super::judge::stated_direction_output(sp)?; // #4292
        let ts = head.get("tool_station");
        m.max_tool_length = scale(rate(ts.and_then(|t| t.get("max_tool_length"))), f);
        m.max_tool_diameter = scale(rate(ts.and_then(|t| t.get("max_tool_diameter"))), f);
        m.spindle_d = scale(rate(sp.and_then(|s| s.get("body_diameter"))), f);
        m.spindle_len = scale(rate(sp.and_then(|s| s.get("body_length"))), f);
        // #7251: a word the reader cannot read refuses the file - never a
        // silent "the whole body is stated".
        m.spindle_nose_only = match sp.and_then(|s| s.get("body_nose_only")) {
            None | Some(serde_json::Value::Null) => false,
            Some(serde_json::Value::Bool(b)) => *b,
            Some(x) => {
                return Err(format!("machine file: spindle.body_nose_only must be true or false, not {x}"));
            }
        };
        m.coolants = parse_coolants(ts.and_then(|t| t.get("coolants")));
        m.live_tool = parse_live_tool(ts.and_then(|t| t.get("live_tool")));
        m.change_drop = changer_length(ts, "change_drop", f)?;
        m.change_reach = changer_length(ts, "change_reach", f)?;
    }
    if m.coolants.is_empty() {
        // Some files keep the option list at the tooling root
        // rather than on the station; either home reads.
        m.coolants = parse_coolants(v.pointer("/tooling/coolants"));
    }
    // #3124: the coolant new operations start on, beside the list (on
    // the first head's station, else at the tooling root).
    m.default_coolant = super::default_coolant::stated_default_coolant(v, parts, &m.coolants)
        .map_err(|(key, rule)| format!("machine file: {key}: {rule}"))?;
    // The spindle inventory (M5.3 C): heads that state a spindle,
    // counted whole-tree; no head states one, no count is stated.
    let nsp = count_spindles(Some(parts));
    m.spindles = (nsp > 0).then_some(nsp);
    // The changer (stage C's capacity number): the tooling tree's
    // `number_of_tools`, a count the file states directly.
    m.tool_count = v
        .pointer("/tooling/number_of_tools")
        .and_then(|n| n.as_u64())
        .map(|n| n as usize)
        .filter(|n| *n > 0);

    let mut listed: Vec<(String, serde_json::Value, bool, Option<String>)> = Vec::new();
    collect_axes(Some(parts), None, &mut listed);

    // Controller speeds, keyed by axis name; the kinematics list
    // decides WHICH axes exist, the controller says how fast they
    // go, and a `"travel"` object (our extension) says how far.
    let ctrl = v.pointer("/controller/synced_configuration/parts");
    let tr_err = |(k, r): (String, String)| format!("machine file: {k}: {r}");
    let mut axes: Vec<AxisLimits> = Vec::new();
    let mut rotary_seq: u32 = 0;
    for (name, part, rotary, parent) in &listed {
        let chain_order = rotary.then(|| {
            let idx = rotary_seq;
            rotary_seq += 1;
            idx
        });
        let c = ctrl.and_then(|c| c.get(name.as_str()));
        // Travel: a length scales with the file's units, an
        // angle is an angle (the length factor would lie). Rates
        // the same law: mm/min scales, deg/min does not.
        let scale_v = if *rotary { 1.0 } else { f };
        let travel = super::stated_travel::stated_travel(name, part.get("travel"), scale_v)?;
        let resolution = scale(rate(part.get("resolution")), scale_v);
        let stroke = if *rotary {
            if part.get("stroke").is_some_and(|v| !v.is_null()) {
                return Err(format!("machine file: axis {name} is a rotary, a stroke is for a linear slide (use travel, in degrees)"));
            }
            None
        } else {
            super::stated_travel::stated_stroke(name, part.get("stroke"), scale_v)?
        };
        // A rotary's stated rotation direction (stage D): three
        // finite numbers or a refusal that names the axis - a
        // garbled tilt vector must never quietly become "no
        // tilt", because the whole RTCP judgment rides on it.
        let mut axis = None;
        if let Some(a) = part.get("axis") {
            let d = a
                .as_array()
                .filter(|v| v.len() == 3)
                .map(|v| [v[0].as_f64(), v[1].as_f64(), v[2].as_f64()]);
            match d {
                Some([Some(x), Some(y), Some(z)]) => {
                    if *rotary && x == 0.0 && y == 0.0 && z == 0.0 {
                        return Err(format!(
                            "machine file: rotary axis {name} states the zero direction"
                        ));
                    }
                    axis = Some([x, y, z]);
                }
                _ => {
                    return Err(format!(
                        "machine file: axis {name} direction must be three finite numbers"
                    ));
                }
            }
        }
        let direction = axis_direction(name, part, *rotary)?;
        let nose_to_axis = super::swing::nose_to_axis(name, part, *rotary, f)?;
        let axis_to_table = super::swing::work_length("axis_to_table", name, part, *rotary, f)?;
        let tr = super::trunnion::parse_axis_fields(name, part, *rotary, f).map_err(tr_err)?;
        if let Some(z) = safe_retract(name, part, *rotary, f)? {
            m.safe_retract_z = Some(z);
        }
        axes.push(AxisLimits {
            name: name.clone(),
            rotary: *rotary,
            feed: scale(rate(c.and_then(|c| c.get("max_normal_speed"))), scale_v),
            rapid: scale(rate(c.and_then(|c| c.get("max_rapid_speed"))), scale_v),
            travel,
            stroke,
            resolution,
            axis,
            direction,
            turns_part: rotary.then(|| super::swing::turns_part(part, true)),
            nose_to_axis,
            axis_to_table,
            parent: rotary.then(|| parent.clone()).flatten(),
            chain_order,
            pivot: tr.pivot,
            offset: tr.offset,
            zero_offset: tr.zero_offset,
            rollover: tr.rollover,
            sign_convention: tr.sign_convention,
        });
    }
    axes.sort_by_key(|a| ctrl_coord(ctrl, &a.name));
    m.axes = axes;
    Ok(())
}

/// A part's `"direction"` (#373). Linear: absent or null is standard,
/// exactly `1` / `-1` states it, anything else refuses naming the axis -
/// a garbled sign must never read as "standard". Rotary: a numeric `-1`
/// refuses (a reversed rotary is not supported); any other value is the
/// rotary's own business (`axis` states its geometry) and is not read.
fn axis_direction(
    name: &str,
    part: &serde_json::Value,
    rotary: bool,
) -> Result<AxisDirection, String> {
    let v = match part.get("direction") {
        None | Some(serde_json::Value::Null) => return Ok(AxisDirection::Standard),
        Some(v) => v,
    };
    let sign = v.as_f64().and_then(AxisDirection::from_sign);
    if rotary {
        return match sign {
            Some(AxisDirection::Inverted) => Err(format!(
                "machine file: rotary axis {name} states direction -1; a reversed rotary is not supported"
            )),
            _ => Ok(AxisDirection::Standard),
        };
    }
    sign.ok_or_else(|| format!("machine file: axis {name} direction must be +1 or -1, not {v}"))
}

/// A part's `"safe_retract"` (#495): the machine-coordinate Z a post
/// retracts to (`G53 G0 Z..`), in the file's length unit. Absent or
/// null is unstated; a finite number on the linear Z states it (zero
/// included - it is a position, not a limit); anything else, or the
/// key on any other axis, refuses naming the axis, because a garbled
/// retract height must never read as "unstated" and fall back to a
/// guess about which way is up.
fn safe_retract(
    name: &str,
    part: &serde_json::Value,
    rotary: bool,
    f: f64,
) -> Result<Option<f64>, String> {
    let v = match part.get("safe_retract") {
        None | Some(serde_json::Value::Null) => return Ok(None),
        Some(v) => v,
    };
    if rotary || name != "Z" {
        return Err(format!(
            "machine file: axis {name} states safe_retract - only the linear Z axis states one"
        ));
    }
    match v.as_f64() {
        Some(z) if z.is_finite() => Ok(Some(z * f)),
        _ => Err(format!(
            "machine file: axis Z safe_retract must be a number, not {v}"
        )),
    }
}

fn ctrl_coord(ctrl: Option<&serde_json::Value>, name: &str) -> i64 {
    ctrl.and_then(|c| c.get(name))
        .and_then(|a| a.get("coordinate"))
        .and_then(|x| x.as_i64())
        .unwrap_or(i64::MAX)
}
