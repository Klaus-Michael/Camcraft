//! Machine installation facts from Camcraft's .mch design and HEIDENHAIN's release-specific NC manuals.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Names are exact identifiers. An absent option list means the installed options are unknown.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ControllerIdentity {
    pub model: String,
    pub nc_software: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub installed_options: Option<Vec<String>>,
}

impl ControllerIdentity {
    pub(super) fn validate(&self) -> Result<(), String> {
        let identifier =
            |s: &str| !s.is_empty() && s.trim() == s && !s.chars().any(char::is_control);
        if !identifier(&self.model) {
            return Err(
                "machine file: controller.identity.model must be a non-empty control identifier"
                    .into(),
            );
        }
        if !identifier(&self.nc_software) {
            return Err("machine file: controller.identity.nc_software must be an exact NC software identifier".into());
        }
        if let Some(options) = &self.installed_options {
            let mut seen = std::collections::BTreeSet::new();
            for option in options {
                if !identifier(option) || !seen.insert(option) {
                    return Err("machine file: controller.identity.installed_options must contain distinct, non-empty option identifiers".into());
                }
            }
        }
        Ok(())
    }
}

/// The physical procedure is separate from the controller language or any post instruction.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ToolChangeMode {
    Manual,
    ManualRetractTop,
    Changer,
}

/// #5258 (#4114): the two facts of one installation that a manual change at
/// the upper change position depends on. The machine owner states each one
/// after a check at the machine; a post refuses the manual-retract-top
/// sequence unless both are true. Both keys are required when the field is
/// stated, so a typing error cannot read as "not verified" in silence.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManualChangeVerified {
    /// The M92 Z datum (Z+0 M92) is the physical upper tool change position.
    pub m92_is_change_position: bool,
    /// The control halts the program on M0 (the operator changes the tool there).
    pub halts_on_m0: bool,
}

/// How a control numbers the D word of a tool call (#4143). SINUMERIK 840D sl
/// Fundamentals 12/2018 section 6.6 ("Type of D programming"): with "D number =
/// cutting edge number" D selects an edge of the active tool (D1 for a one-edge
/// cutter); with free D numbers the shop assigns them, and some set D equal to T.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DNumberRule {
    FirstEdge,
    ToolNumber,
}

impl DNumberRule {
    pub fn word(self) -> &'static str {
        match self {
            Self::FirstEdge => "first-edge",
            Self::ToolNumber => "tool-number",
        }
    }
}

/// #7077: the NC word a Siemens 840D installation calls to change the tool.
/// `tooling.tool_change` stays the physical procedure (`manual` / `changer`).
/// This key is the posted block word (a builder subprogram such as `L6`).
/// Unstated, the 840D post writes one block `T n D M6`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChangeCall {
    pub call: String,
    /// When true, the D word is its own block after the call. Unstated is
    /// false: T and D share a block, and the call follows.
    #[serde(default)]
    pub d_after: bool,
}

impl ChangeCall {
    /// The call must be an 840D subprogram name, not only one block word: a
    /// one-letter address word (`D0`, `Z5`, `M30`, `G53`, `T2`) is one block
    /// too, and the control would run it as a command. SINUMERIK 840D sl
    /// Fundamentals, "Program names": `L` and up to 7 digits, or a name whose
    /// first two characters are letters (or `_` and a letter), then letters,
    /// digits or `_`. We keep a 32-character cap.
    fn validate(&self) -> Result<(), String> {
        let bytes = self.call.as_bytes();
        let name_char = |c: &u8| c.is_ascii_alphanumeric() || *c == b'_';
        let l_number = bytes.first() == Some(&b'L')
            && (2..=8).contains(&bytes.len())
            && bytes.iter().skip(1).all(u8::is_ascii_digit);
        let first = bytes.first().copied();
        let second = bytes.get(1).copied();
        let two_letters = matches!(first, Some(c) if c.is_ascii_alphabetic() || c == b'_')
            && second.is_some_and(|c| c.is_ascii_alphabetic());
        let named = two_letters && bytes.len() <= 32 && bytes.iter().skip(2).all(name_char);
        if l_number || named {
            Ok(())
        } else {
            Err(format!(
                "machine file: tooling.change_call.call must be an 840D subprogram name (L and 1 to 7 digits, or two letters first - or underscore and a letter - then letters, digits or underscore, at most 32 characters), not {:?}",
                self.call
            ))
        }
    }

    /// The setup-sheet sentence. Our own words. No nested parentheses.
    #[must_use]
    pub fn sheet_line(&self) -> String {
        if self.d_after {
            format!("Tool change call {}, then D - stated by the machine", self.call)
        } else {
            format!("Tool change call {} after T and D - stated by the machine", self.call)
        }
    }
}

/// The Haas control generation stated by a machine file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HaasControl {
    Classic,
    Ngc,
}

pub(crate) fn haas_control(v: &Value) -> Result<Option<HaasControl>, String> {
    v.pointer("/controller/haas_control")
        .filter(|value| !value.is_null())
        .map(|value| serde_json::from_value(value.clone()))
        .transpose()
        .map_err(|e| format!("machine file: controller.haas_control: {e}"))
}

/// The sender program that runs a Grbl 1.1 program on the machine (#7321).
/// Unstated is `None`: the Grbl 1.1 post then writes its M0 tool change.
/// `carbide-motion`: Carbide 3D's guide "Supported G-codes" lists M6 as
/// the tool change of Carbide Motion and M0 as "Program Pause and End",
/// so the Grbl 1.1 post refuses each M0 stop by name on such a machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GrblControl {
    CarbideMotion,
}

pub(crate) fn grbl_control(v: &Value) -> Result<Option<GrblControl>, String> {
    v.pointer("/controller/grbl_control")
        .filter(|value| !value.is_null())
        .map(|value| serde_json::from_value(value.clone()))
        .transpose()
        .map_err(|e| format!("machine file: controller.grbl_control: {e}"))
}

/// NC language mode for a SINUMERIK 840D machine (#7076). Unstated is `None`:
/// the 840D post keeps ISO dialect M (#4313). `siemens` emits native
/// `CYCLE81`-`CYCLE85` hole cycles without `G73`/`G80`-`G89` ISO words for
/// controls without the ISO dialect M (`G291`) option.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SinumerikLanguage {
    Siemens,
    IsoDialectM,
}

pub(crate) fn sinumerik_language(v: &Value) -> Result<Option<SinumerikLanguage>, String> {
    v.pointer("/controller/sinumerik_language")
        .filter(|value| !value.is_null())
        .map(|value| serde_json::from_value(value.clone()))
        .transpose()
        .map_err(|e| format!("machine file: controller.sinumerik_language: {e}"))
}

/// Optional `controller.sinumerik_cycle832` switch (#7076) allowing a machine
/// file to enable or disable `CYCLE832` high-speed smoothing on 840D controls.
pub(crate) fn sinumerik_cycle832(v: &Value) -> Result<Option<bool>, String> {
    v.pointer("/controller/sinumerik_cycle832")
        .filter(|value| !value.is_null())
        .map(|value| serde_json::from_value(value.clone()))
        .transpose()
        .map_err(|e| format!("machine file: controller.sinumerik_cycle832: {e}"))
}

/// Fanuc lathe G code system stated by a machine file (#6321).
/// The letters stay `A`, `B` and `C`. Unstated is `None`. The Fanuc
/// lathe post reads unstated as system A and refuses B and C by name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GCodeSystem {
    #[serde(rename = "A")]
    A,
    #[serde(rename = "B")]
    B,
    #[serde(rename = "C")]
    C,
}

impl GCodeSystem {
    /// The setup-sheet sentence. Our own words. No nested parentheses.
    #[must_use]
    pub fn sheet_line(self) -> &'static str {
        match self {
            Self::A => "G code system A, parameter 3401 bits 6 and 7 = 0",
            Self::B => "G code system B, parameter 3401 bit 6 = 1 - the Fanuc lathe post refuses system B",
            Self::C => "G code system C, parameter 3401 bit 7 = 1 - the Fanuc lathe post refuses system C",
        }
    }
}

pub(crate) fn g_code_system(v: &Value) -> Result<Option<GCodeSystem>, String> {
    v.pointer("/controller/g_code_system")
        .filter(|value| !value.is_null())
        .map(|value| serde_json::from_value(value.clone()))
        .transpose()
        .map_err(|e| format!("machine file: controller.g_code_system: {e}"))
}

/// The installation facts of the file form, by JSON pointer. A file-form
/// input with one of them is parsed and mirrored, so the script sees each
/// stated limit. `controller.g_code_system` is not in this list: the post
/// reads it from the raw file (`script_props`). Listing it would mirror
/// `lathe.mch` and change words the raw door does not write.
pub(crate) const FACT_KEYS: [&str; 8] = [
    "/controller/identity",
    "/controller/haas_control",
    "/tooling/tool_change",
    "/tooling/manual_change_verified",
    "/tooling/d_number",
    "/tooling/change_call",
    "/tooling/max_tool_number",
    "/controller/work_offset_max",
];

/// The controller file form and the post engine's static form can both carry
/// installation facts. A mixed input has two sources for a limit or capability.
/// Refuse it before the CLI or API can discard a stated limit during mirroring.
pub(crate) fn check_input_form(v: &Value) -> Result<(), String> {
    if v.pointer("/kinematics/default/parts").is_none()
        || FACT_KEYS
            .iter()
            .all(|k| v.pointer(k).is_none_or(Value::is_null))
    {
        return Ok(());
    }
    const STATIC_KEYS: &[&str] = &[
        "capabilities",
        "coolants",
        "coordinateRotation",
        "feedRateMax",
        "invertedAxes",
        "kind",
        "liveTool",
        "name",
        "rapidRate",
        "rigidTapping",
        "rtcp",
        "safeRetractZ",
        "signConvention",
        "spindleMax",
        "spindleMin",
        "spindleRanges",
        "spindles",
        "units",
        "additionalLinearAxes",
    ];
    let key = if v.pointer("/kinematics/static").is_some() {
        Some("kinematics.static")
    } else {
        STATIC_KEYS.iter().copied().find(|k| v.get(*k).is_some())
    };
    if let Some(key) = key {
        return Err(format!(
            "machine file: {key} is a static post property; a machine declaring installation facts with kinematics.default.parts must use the file form"
        ));
    }
    Ok(())
}

pub(crate) fn identity(v: &Value) -> Result<Option<ControllerIdentity>, String> {
    let Some(value) = v.pointer("/controller/identity").filter(|v| !v.is_null()) else {
        return Ok(None);
    };
    let control: ControllerIdentity = serde_json::from_value(value.clone())
        .map_err(|e| format!("machine file: controller.identity: {e}"))?;
    control.validate()?;
    Ok(Some(control))
}

/// #4087: the highest tool number the control's tool table holds (the
/// iTNC 530 tool table has MP 7260 lines). A whole number of 1 or more.
pub(crate) fn max_tool_number(v: &Value) -> Result<Option<u32>, String> {
    let Some(value) = v.pointer("/tooling/max_tool_number").filter(|v| !v.is_null()) else {
        return Ok(None);
    };
    match value.as_u64().map(u32::try_from) {
        Some(Ok(n)) if n >= 1 => Ok(Some(n)),
        _ => Err(format!(
            "machine file: tooling.max_tool_number must be a whole number of 1 or more, not {value}"
        )),
    }
}

/// #5556: `general.pallet_changer`, true or false. Absent is false (no
/// shuttle). A top-level `pallet_changer` is not a second key. A value
/// that is not true or false is refused by name.
pub(crate) fn pallet_changer(v: &Value) -> Result<bool, String> {
    if let Some(top) = v.get("pallet_changer").filter(|x| !x.is_null()) {
        return Err(format!(
            "machine file: pallet_changer is not a machine key (state general.pallet_changer); found {top}"
        ));
    }
    match v.pointer("/general/pallet_changer") {
        None | Some(Value::Null) => Ok(false),
        Some(Value::Bool(b)) => Ok(*b),
        Some(x) => Err(format!(
            "machine file: general.pallet_changer must be true or false, not {x}"
        )),
    }
}

/// #4088: the highest work offset number the control holds (on a Heidenhain
/// control, the last row of the preset table). A whole number from 1 to {bound} (MAX_BOUND).
pub(crate) fn work_offset_max(v: &Value) -> Result<Option<u32>, String> {
    let Some(value) = v.pointer("/controller/work_offset_max").filter(|v| !v.is_null()) else {
        return Ok(None);
    };
    let bound = crate::post::work_offset::MAX_BOUND;
    match value.as_u64().map(u32::try_from) {
        Some(Ok(n)) if (1..=bound).contains(&n) => Ok(Some(n)),
        _ => Err(format!(
            "machine file: controller.work_offset_max must be a whole number from 1 to {bound}, not {value}"
        )),
    }
}

pub(crate) fn tool_change(v: &Value) -> Result<Option<ToolChangeMode>, String> {
    v.pointer("/tooling/tool_change")
        .filter(|v| !v.is_null())
        .map(|value| serde_json::from_value(value.clone()))
        .transpose()
        .map_err(|e| format!("machine file: tooling.tool_change: {e}"))
}

/// #5258: `tooling.manual_change_verified`, both flags required and boolean.
pub(crate) fn manual_change_verified(v: &Value) -> Result<Option<ManualChangeVerified>, String> {
    v.pointer("/tooling/manual_change_verified")
        .filter(|v| !v.is_null())
        .map(|value| serde_json::from_value(value.clone()))
        .transpose()
        .map_err(|e| format!("machine file: tooling.manual_change_verified: {e}"))
}

pub(crate) fn d_number(v: &Value) -> Result<Option<DNumberRule>, String> {
    v.pointer("/tooling/d_number")
        .filter(|v| !v.is_null())
        .map(|value| serde_json::from_value(value.clone()))
        .transpose()
        .map_err(|e| format!("machine file: tooling.d_number: {e}"))
}

/// #7077: `tooling.change_call`, an 840D subprogram name. Absent or null is unstated.
pub(crate) fn change_call(v: &Value) -> Result<Option<ChangeCall>, String> {
    let Some(value) = v.pointer("/tooling/change_call").filter(|v| !v.is_null()) else {
        return Ok(None);
    };
    let call: ChangeCall = serde_json::from_value(value.clone())
        .map_err(|e| format!("machine file: tooling.change_call: {e}"))?;
    call.validate()?;
    Ok(Some(call))
}
