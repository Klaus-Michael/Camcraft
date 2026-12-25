//! How the open operation's height levels show in the viewport (#8321):
//! as full rectangles while the Heights section of its page is on screen,
//! else as one thin ruler of coloured arrows at a corner of the same
//! rectangle, so the levels do not lie over the toolpath.
//! Provenance: our own display choice over our own height planes; no
//! vendor material consulted.

use camcraft_app::cl::TiltedFrame;
use camcraft_app::geometry::Point3;

use crate::egui_app::op_tabs::SEC_HEIGHTS;
use crate::interact::{self, HeightPlane, push_line};
use crate::state::State;

/// An arrow head's length, as a part of the rectangle's diagonal.
const HEAD: f64 = 0.03;
/// The half width of a head, as a part of its length.
const HEAD_HALF_WIDTH: f64 = 0.4;
/// Levels closer than this (mm) share one point of the ruler.
const SAME_LEVEL: f64 = 1e-6;

/// Whether the Heights section of the operation page is on screen: its fold
/// group or tab is open, and Properties shows.
fn heights_on_screen(state: &State) -> bool {
    state.panels_open.properties && state.properties_shown && state.section_shown(SEC_HEIGHTS)
}

/// The ruler's XY in the plane frame: the back right corner of the planes'
/// rectangle, thus clear of the stock, and beside the part (not in front of
/// it) in the default view. With it, the length of a full arrow head.
fn corner(state: &State) -> Option<([f64; 2], f64)> {
    let [x0, y0, x1, y1] = interact::plane_rect(state)?;
    Some(([x1, y1], (x1 - x0).hypot(y1 - y0) * HEAD))
}

/// The overlay lines of the height levels.
pub(crate) fn lines(state: &State) -> Vec<[f32; 6]> {
    if heights_on_screen(state) {
        return interact::height_plane_lines(state);
    }
    let mut planes = interact::height_planes(state);
    if planes.is_empty() {
        return Vec::new();
    }
    let Some((at, head)) = corner(state) else {
        return Vec::new();
    };
    planes.sort_by(|a, b| b.z.total_cmp(&a.z));
    let frame = crate::height_display::frame(state).ok().flatten();
    ruler(&planes, frame.as_ref(), at, head)
}

/// The ruler through `planes`, highest first: an up arrow at the highest
/// level, then to each lower level a segment in that level's colour that
/// ends in a down arrow on it.
fn ruler(planes: &[HeightPlane], frame: Option<&TiltedFrame>, [x, y]: [f64; 2], head: f64) -> Vec<[f32; 6]> {
    let mut out = Vec::new();
    let point = |dx: f64, dy: f64, z: f64| -> Point3 { crate::height_display::point(frame, x + dx, y + dy, z) };
    // Four strokes from the tip, so that a head reads from each side.
    // `back` is the signed Z from the tip to the head's base.
    let arrow = |out: &mut Vec<[f32; 6]>, z: f64, back: f64, rgb: [f32; 3]| {
        let w = back.abs() * HEAD_HALF_WIDTH;
        for (dx, dy) in [(w, 0.0), (-w, 0.0), (0.0, w), (0.0, -w)] {
            push_line(out, point(0.0, 0.0, z), point(dx, dy, z + back), rgb);
        }
    };
    let Some(top) = planes.first() else {
        return out;
    };
    let gaps = || planes.windows(2).map(|p| p[0].z - p[1].z).filter(|gap| *gap > SAME_LEVEL);
    // Two heads can share the first segment: each keeps to its own half.
    arrow(&mut out, top.z, -gaps().next().map_or(head, |gap| head.min(gap * 0.5)), top.rgb);
    for pair in planes.windows(2) {
        let (from, to) = (&pair[0], &pair[1]);
        let gap = from.z - to.z;
        if gap > SAME_LEVEL {
            push_line(&mut out, point(0.0, 0.0, from.z), point(0.0, 0.0, to.z), to.rgb);
            arrow(&mut out, to.z, head.min(gap * 0.5), to.rgb);
        }
    }
    out
}

/// The name tags of the height levels: at the rectangles' edge, or at the
/// ruler's arrow tips.
pub(crate) fn labels(state: &State, aspect: f64) -> Vec<([f32; 2], [f32; 3], &'static str)> {
    if heights_on_screen(state) {
        return interact::height_plane_labels(state, aspect);
    }
    crate::frame_memo::scene_scope(|| {
        let planes = interact::height_planes(state);
        if planes.is_empty() {
            return Vec::new();
        }
        let Some(([x, y], _)) = corner(state) else {
            return Vec::new();
        };
        let mvp = state.cam.mvp(aspect);
        let frame = crate::height_display::frame(state).ok().flatten();
        planes
            .into_iter()
            .filter_map(|plane| {
                let p = crate::height_display::point(frame.as_ref(), x, y, plane.z);
                let uv = interact::project_uv(&mvp, [p.x, p.y, p.z])?;
                Some((uv.map(|c| c.clamp(0.0, 1.0)), plane.rgb, plane.name))
            })
            .collect()
    })
}
