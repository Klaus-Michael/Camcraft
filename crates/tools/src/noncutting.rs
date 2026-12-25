//! The tools that cut no chip (#108, #670): a touch probe and a plasma torch, built as `Tool` records so the tool table, the reach laws and the post read them like any cutter. Split from `tools.rs` along that seam (#987 source budget); structure only.
//!
//! Provenance: a touch probe's stylus ball and body, and a plasma torch's
//! kerf and body, as public machine-tool and cutting-machine handbooks
//! describe them; the nominal numbers are our own.

use crate::tools::{Tool, ToolKind};

/// A touch probe of stylus ball `ball_d` mm over a stylus `stylus_len` mm
/// long (#108): the ball is the whole tip (corner = radius), the probe
/// body rides as the shank band. `rpm` and `feed` are nominal - the
/// probe turns no spindle, and the Probe operation states its own
/// seek and measure feeds - but every tool states them positive.
#[must_use]
pub fn probe_tool(ball_d: f64, stylus_len: f64) -> Tool {
    Tool {
        kind: ToolKind::Probe,
        diameter: ball_d,
        corner_r: ball_d * 0.5,
        tip_angle: 0.0,
        thread_form: Default::default(),
        pitch: 0.0,
        pitch_min: 0.0,
        thread_hand: Default::default(),
        cutter_hand: Default::default(),
        nose_radius: 0.0,
        width: 0.0,
        flute_len: stylus_len,
        shank_d: 20.0,
        shank_len: 40.0,
        holder_d: 0.0,
        holder_len: 0.0,
        material_group: String::new(),
        rpm: 1.0,
        feed: 300.0,
        tool_material: None,
        flutes: None,
        center_cutting: false,
        orientation: None,
        catalog: crate::catalog_fields::ToolCatalog::default(),
        cutting: Vec::new(),
        outline: Vec::new(),
        turning: None,
        tip_form: Default::default(),
        tip_diameter: 0.0,
        form: None,
        indexable: None,
        manual_load: false,
        max_chip_load: None,
    }
}

/// A plasma torch of kerf width `kerf` mm (#670): the kerf rides as the
/// diameter, no corner, no spindle (rpm 0), the torch body as a plain
/// shank. `feed` is a nominal starting value - the plasma op states its
/// own (or leaves it to the controller's material table).
#[must_use]
pub fn torch_tool(kerf: f64) -> Tool {
    Tool {
        kind: ToolKind::Torch,
        diameter: kerf,
        corner_r: 0.0,
        tip_angle: 0.0,
        thread_form: Default::default(),
        pitch: 0.0,
        pitch_min: 0.0,
        thread_hand: Default::default(),
        cutter_hand: Default::default(),
        nose_radius: 0.0,
        width: 0.0,
        flute_len: 10.0,
        shank_d: 30.0,
        shank_len: 100.0,
        holder_d: 0.0,
        holder_len: 0.0,
        material_group: "mild steel".into(),
        rpm: 0.0,
        feed: 2500.0,
        tool_material: None,
        flutes: None,
        center_cutting: false,
        orientation: None,
        catalog: crate::catalog_fields::ToolCatalog::default(),
        cutting: Vec::new(),
        outline: Vec::new(),
        turning: None,
        tip_form: Default::default(),
        tip_diameter: 0.0,
        form: None,
        indexable: None,
        manual_load: false,
        max_chip_load: None,
    }
}
