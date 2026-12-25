//! Machine-to-post matching rules (#6077): control family, machine kind,
//! and axis-count compatibility for built-in posts.
//!
//! Provenance: our own matching model over the declarations in `.mch` and
//! `.cps` files; no vendor material.

use camcraft_app::machine::{Kind, Machine};
use camcraft_app::posting;

/// Control families declared by built-in posts and machine files.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::egui_app) enum ControlFamily {
    Fanuc,
    Haas,
    Sinumerik,
    Heidenhain,
    Mazak,
    PathPilot,
    Grbl,
    TinyG,
    LinuxCnc,
    Carvera,
    Mach4,
    Mach3,
    RichAuto,
    Sodick,
    Agie,
    Centroid,
    Brother,
}

/// Capabilities declared by a post for machine matching.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct PostSpec {
    pub control_family: Option<ControlFamily>,
    pub min_axes: Option<usize>,
    pub max_axes: Option<usize>,
}

/// Matching data extracted from the mounted machine. Any `None` field
/// means the machine did not declare that dimension and filters nothing on it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::egui_app) struct MachineFilter {
    pub kind: Option<Kind>,
    pub axis_count: Option<usize>,
    pub control_family: Option<ControlFamily>,
    pub named_post: Option<String>,
}

impl MachineFilter {
    pub(in crate::egui_app) fn from_machine(machine: Option<&Machine>) -> Self {
        let Some(m) = machine else {
            return Self::default();
        };
        let kind = (m.kind.is_some() || !m.axes.is_empty()).then(|| camcraft_app::machine::kind(Some(m)));
        let axis_count = (!m.axes.is_empty()).then_some(m.axes.len());
        let named_post = m
            .post
            .as_deref()
            .map(|p| posting::aliases::current_name(p).to_owned());
        let control_family = m
            .haas_control
            .map(|_| ControlFamily::Haas)
            .or_else(|| {
                m.controller_identity
                    .as_ref()
                    .and_then(|id| control_family_from_text(&id.model))
            })
            .or_else(|| {
                named_post.as_deref().and_then(|name| {
                    spec(name)
                        .and_then(|s| s.control_family)
                        .or_else(|| control_family_from_text(name))
                })
            });
        Self { kind, axis_count, control_family, named_post }
    }
}

/// Infer a control family from a controller model or post name string.
pub(super) fn control_family_from_text(text: &str) -> Option<ControlFamily> {
    let low = text.to_ascii_lowercase();
    if low.contains("heidenhain") || low.contains("itnc") || low.contains("tnc") {
        Some(ControlFamily::Heidenhain)
    } else if low.contains("sinumerik") || low.contains("siemens") || low.contains("840d") || low.contains("810m") || low.contains("828d") {
        Some(ControlFamily::Sinumerik)
    } else if low.contains("pathpilot") || low.contains("tormach") {
        Some(ControlFamily::PathPilot)
    } else if low.contains("haas") {
        Some(ControlFamily::Haas)
    } else if low.contains("fanuc") || low.contains("doosan") {
        Some(ControlFamily::Fanuc)
    } else if low.contains("grbl") || low.contains("fluidnc") || low.contains("g-edm") || low.contains("gedm") {
        Some(ControlFamily::Grbl)
    } else if low.contains("tinyg") {
        Some(ControlFamily::TinyG)
    } else if low.contains("linuxcnc") {
        Some(ControlFamily::LinuxCnc)
    } else if low.contains("carvera") || low.contains("makera") {
        Some(ControlFamily::Carvera)
    } else if low.contains("mach4") {
        Some(ControlFamily::Mach4)
    } else if low.contains("mach3") {
        Some(ControlFamily::Mach3)
    } else if low.contains("mazak") || low.contains("mazatrol") {
        Some(ControlFamily::Mazak)
    } else if low.contains("richauto") {
        Some(ControlFamily::RichAuto)
    } else if low.contains("sodick") || low.contains("ln2w") || low.contains("mark 21") {
        Some(ControlFamily::Sodick)
    } else if low.contains("agie") {
        Some(ControlFamily::Agie)
    } else if low.contains("centroid") {
        Some(ControlFamily::Centroid)
    } else if low.contains("brother") {
        Some(ControlFamily::Brother)
    } else {
        None
    }
}

/// Declared control family and axis range for each built-in post.
pub(super) fn spec(name: &str) -> Option<PostSpec> {
    use ControlFamily::*;
    let s = |cf: Option<ControlFamily>, min: usize, max: usize| PostSpec {
        control_family: cf,
        min_axes: Some(min),
        max_axes: Some(max),
    };
    Some(match name {
        "Fanuc" => s(Some(Fanuc), 3, 5),
        "Haas" => s(Some(Haas), 3, 5),
        "Siemens 840D" | "Siemens 810M" => s(Some(Sinumerik), 3, 3),
        "Heidenhain" | "Heidenhain Klartext" => s(Some(Heidenhain), 3, 3),
        "Mazak" => s(Some(Mazak), 3, 3),
        "Tormach PathPilot" => s(Some(PathPilot), 3, 4),
        "grblHAL" => s(Some(Grbl), 3, 4),
        "TinyG" => s(Some(TinyG), 3, 3),
        "LinuxCNC" => s(Some(LinuxCnc), 3, 4),
        "Grbl 1.1" | "FluidNC" => s(Some(Grbl), 3, 3),
        "Doosan DNM" => s(Some(Fanuc), 3, 5),
        "Makera Carvera" => s(Some(Carvera), 3, 3),
        "Mach4" => s(Some(Mach4), 3, 5),
        "RichAuto DSP A11" => s(Some(RichAuto), 3, 3),
        "Mach3" => s(Some(Mach3), 3, 3),
        "Centroid CNC12 Mill" => s(Some(Centroid), 3, 3),
        "Fanuc Lathe" => s(Some(Fanuc), 2, 4),
        "Doosan Puma Lathe" => s(Some(Fanuc), 2, 2),
        "Haas Lathe" => s(Some(Haas), 2, 2),
        "Siemens Sinumerik Lathe" => s(Some(Sinumerik), 2, 2),
        "Centroid CNC12 Lathe" => s(Some(Centroid), 2, 2),
        "Tormach PathPilot Lathe" => s(Some(PathPilot), 2, 2),
        "Tormach PathPilot Plasma" => s(Some(PathPilot), 2, 3),
        "Generic ISO Wire EDM" => s(None, 2, 5),
        "Sodick Wire EDM (Mark 21)" => s(Some(Sodick), 2, 2),
        "Sodick Wire EDM (LN2W)" => s(Some(Sodick), 2, 4),
        n if n == posting::agie::POST => s(Some(Agie), 2, 5),
        "G-EDM Wire EDM" => s(Some(Grbl), 2, 2),
        "Brother HS Wire EDM" => s(Some(Brother), 2, 4),
        "Sinker EDM (ISO)" => s(None, 3, 3),
        "Grbl 1.1 Laser" => s(Some(Grbl), 2, 3),
        _ => return None,
    })
}

/// Why a post does not match the mounted machine: the first dimension that
/// differs, in the order kind, axis count, control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mismatch {
    Kind(Kind),
    Axes(usize),
    Control,
}

impl Mismatch {
    /// The reason in words, for the detail card and the hover text.
    pub(in crate::egui_app) fn words(self) -> String {
        match self {
            Self::Kind(kind) => format!("Does not serve {} machines", kind.label()),
            Self::Axes(n) => format!("Does not support a machine with {n} axes"),
            Self::Control => "Is for a different control than the machine's".to_owned(),
        }
    }
}

/// Why a post with `kind_ok` and optional `spec` does not match `filter`;
/// `None`: it matches.
pub(super) fn why_not_spec(filter: &MachineFilter, kind_ok: bool, post: Option<PostSpec>) -> Option<Mismatch> {
    if let Some(kind) = filter.kind
        && !kind_ok
    {
        return Some(Mismatch::Kind(kind));
    }
    let post = post?;
    if let Some(axes) = filter.axis_count
        && (post.min_axes.is_some_and(|min| axes < min) || post.max_axes.is_some_and(|max| axes > max))
    {
        return Some(Mismatch::Axes(axes));
    }
    if let Some(cf) = filter.control_family
        && post.control_family.is_some_and(|pf| pf != cf)
    {
        return Some(Mismatch::Control);
    }
    None
}

/// Why built-in post `name` does not match `filter`; `None`: it matches.
pub(super) fn why_not_builtin(name: &str, filter: &MachineFilter) -> Option<Mismatch> {
    let kind_ok = filter.kind.is_none_or(|k| posting::post_serves(name, k));
    why_not_spec(filter, kind_ok, spec(name))
}

/// Whether a post with `kind_ok` and optional `spec` matches `filter`.
#[cfg(test)]
pub(super) fn fits_spec(filter: &MachineFilter, kind_ok: bool, post: Option<PostSpec>) -> bool {
    why_not_spec(filter, kind_ok, post).is_none()
}

/// Whether built-in post `name` fits `filter`.
#[cfg(test)]
pub(super) fn fits_builtin(name: &str, filter: &MachineFilter) -> bool {
    why_not_builtin(name, filter).is_none()
}
