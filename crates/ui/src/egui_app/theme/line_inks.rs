//! The viewport line-ink table (#4209): the display-sRGB floats that the
//! viewport's lines, overlays and shaders draw with - the ground grid, the
//! heights planes, the region, retract, cut, pick and hover overlays, the
//! sketch, envelope and machine lines and the edge inks - on a dark and on a light
//! viewport ground (#698). Like the verdict palettes they are part of the
//! token table but stay ours: no theme-file key sets them. A `Tokens`
//! column holds 8-bit `Color32` values, and these are GPU floats that 8
//! bits cannot hold exactly (0.95 is 242.25 / 255), so a token would move
//! each value. Values moved unchanged out of `interact.rs`,
//! `sketch_overlay.rs`, `work_envelope.rs`, `boundary_viz.rs`,
//! `align_pick_viz.rs`, `colorvision.rs` and `ground_ink.rs`;
//! `theme_files::line_inks` pins each one.
//! Provenance: our own palette numbers (M13.4, #698, #1507); no vendor
//! material consulted.

/// One set of viewport line inks, for one viewport ground.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LineInks {
    /// The colour the ground grid fades to at its rim (the old dark
    /// render-pass clear colour; the live clear colour is the `viewport`
    /// token).
    pub grid_fade: [f32; 3],
    /// The minor and the major ground grid lines.
    pub grid_minor: [f32; 3],
    pub grid_major: [f32; 3],
    /// The machining-region overlay.
    pub region: [f32; 3],
    /// The clearance-height plane.
    pub clearance: [f32; 3],
    /// The retract-height plane.
    pub retract: [f32; 3],
    /// The cut-depth plane and the cut overlays.
    pub cut: [f32; 3],
    /// The face and edge pick (violet).
    pub pick: [f32; 3],
    /// The same violet in 0..255, for the egui painter of the align pick.
    pub pick8: [u8; 3],
    /// The sketch profile lines and the open ends of a sketch.
    pub sketch: [f32; 3],
    pub open_end: [f32; 3],
    /// The machine work envelope box.
    pub envelope: [f32; 3],
    /// The generated machine model of the viewport (#6868).
    pub machine: [f32; 3],
    /// The boundary hover.
    pub hover: [f32; 3],
    /// The Geometry-list row hover (#1507).
    pub row_hover: [f32; 3],
    /// The shaded-mode edge and the wireframe line (viewport `fs_edge`);
    /// both are inputs of the colour-vision gate.
    pub edge_dark: [f32; 3],
    pub edge_wire: [f32; 3],
}

impl LineInks {
    /// The house inks on the dark viewport, exactly the old consts.
    pub const DARK_GROUND: LineInks = LineInks {
        grid_fade: [0.09, 0.10, 0.12],
        grid_minor: [0.16, 0.17, 0.20],
        grid_major: [0.23, 0.25, 0.29],
        region: [0.95, 0.58, 0.15],
        clearance: [0.55, 0.60, 0.68],
        retract: [0.40, 0.70, 0.95],
        cut: [0.90, 0.35, 0.30],
        pick: [0.72, 0.44, 0.86],
        pick8: [184, 112, 219],
        sketch: [0.35, 0.85, 0.95],
        open_end: [0.95, 0.25, 0.80],
        envelope: [0.35, 0.55, 0.70],
        machine: [0.50, 0.56, 0.62],
        hover: [1.0, 0.85, 0.40],
        row_hover: [1.00, 0.25, 0.75],
        edge_dark: [0.06, 0.07, 0.09],
        // #7557: lifted from (0.62, 0.66, 0.72) so the selected wire (SolidCraft's
        // `sel_face`) stays 20 apart from it under every eye.
        edge_wire: [0.72, 0.76, 0.82],
    };

    /// The inks on a light viewport (#698): the overlays and the wire flip
    /// to darker inks that clear 3:1 on the light ground. Each other row
    /// is the dark row; its draw site reads that row on each ground.
    pub const LIGHT_GROUND: LineInks = LineInks {
        region: [0.70, 0.35, 0.00],
        retract: [0.05, 0.40, 0.75],
        cut: [0.70, 0.12, 0.10],
        pick: [0.45, 0.15, 0.62],
        hover: [0.70, 0.40, 0.00],
        row_hover: [0.85, 0.00, 0.50],
        edge_wire: [0.20, 0.23, 0.28],
        ..LineInks::DARK_GROUND
    };

    /// The set for a ground: the light set when the ground reads light.
    #[must_use]
    pub const fn for_ground(light: bool) -> &'static LineInks {
        if light {
            &LineInks::LIGHT_GROUND
        } else {
            &LineInks::DARK_GROUND
        }
    }
}
