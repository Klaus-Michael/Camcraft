//! The viewport's feature click and hover (#692 step 2): every Face, Edge
//! and Vertex pick - operation geometry, a boundary, the Setups page's
//! plane and axis rows, the picks the WCS origin chips read - resolves
//! through the app's one pick rule (`camcraft_app::pick::pick_selection`):
//! the front-most visible surface, then a feature point, a feature edge or
//! the welded face under the cursor, only among the kinds the asking tool
//! accepts. Nothing here measures geometry; it builds the camera's ray,
//! says which kinds the armed tool takes, and routes the answer to the
//! draft or command that already owned that click.
//!
//! Provenance: our own routing over our own pick API; the pixel-to-mm
//! scale is the pinhole camera's (2 tan(fov/2) depth per image height) -
//! general computer-graphics practice. No vendor material consulted.

use camcraft_app::operation::{FeatureSel, GeoSel};
use camcraft_app::pick::{self, EdgeUnit, FeaturePick, PickKinds, PickQuery, PickRay, PickTarget, Projection};

use crate::axis_pick::AxisBy;
use crate::interact::{Mods, queue_boundary_pick, queue_feature_pick_as, ray_at};
use crate::state::{GeoPick, HoverHit, State};
use crate::viewport::ProjectionMode;

/// How close a feature edge must draw to the cursor to be pickable, in
/// logical px - the same tolerance the anchor markers use.
pub(crate) const PICK_EDGE_PX: f32 = 12.0;

/// How close a feature point must draw to the cursor to be pickable, px.
pub(crate) const PICK_POINT_PX: f32 = 8.0;

/// What the asking tool takes right now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Ask {
    pub kinds: PickKinds,
    /// What an edge pick selects.
    pub unit: EdgeUnit,
}

impl Ask {
    /// The snap radius, px: a point's when only points are taken.
    fn px(self) -> f32 {
        if self.kinds.points && !self.kinds.edges { PICK_POINT_PX } else { PICK_EDGE_PX }
    }

    /// What a miss says is missing.
    fn noun(self) -> &'static str {
        match (self.kinds.faces, self.kinds.edges, self.kinds.points) {
            (true, _, _) => "face",
            (false, true, _) => "edge",
            _ => "vertex",
        }
    }
}

/// The kinds the armed tool accepts: a fixture locate draft first (faces
/// and points, #561), then the three-points plane (by pick mode, #555),
/// then the Setups page rows (the plane
/// takes faces only, #554; an axis one straight edge or two points, #557),
/// else the pick mode (Edge falls back to the face between the edges). A
/// boundary and an axis take one run per edge click; Alt one segment.
/// Centres of round edges (#692) are opt-in: only the point takers that
/// read one - the three points and an axis by two points - ask for them.
pub(crate) fn ask(state: &State, mods: Mods) -> Ask {
    if state.wcs_ui.pick_circle {
        return crate::wcs_circle_pick::CIRCLE_ASK; // #739: the WCS circle-centre pick
    }
    if crate::measure_pick::collecting(state) {
        // #5176: Measure reads a face, one edge run or a point.
        let unit = if mods.alt { EdgeUnit::Segment } else { EdgeUnit::Run };
        return Ask { kinds: PickKinds { faces: true, edges: true, points: true, centres: false }, unit };
    }
    let chain = if mods.alt {
        EdgeUnit::Segment
    } else if state.boundary_pick.is_some()
        || crate::axis_pick::collecting(state)
        || crate::wcs_pick::collecting(state)
    {
        // #701: a role pick takes one run per edge click too, like a boundary.
        EdgeUnit::Run
    } else if mods.double {
        // #7559: a double-click takes the whole loop or tangent chain
        // (`edge_pick`), as in SolidCraft. Shift adds and removes.
        EdgeUnit::Chain
    } else {
        // #1505: a plain or Ctrl click is exactly the edge under the
        // cursor, never the tangent chain it happens to lie on.
        EdgeUnit::Run
    };
    let mode = match state.geo_pick {
        GeoPick::Edge => PickKinds { faces: true, ..PickKinds::EDGES },
        GeoPick::Vertex => PickKinds::POINTS,
        GeoPick::Face | GeoPick::Model => PickKinds::FACES,
    };
    let kinds = if state.locate_pick.is_some() {
        // #561: a mate is a face or a point, whichever is under the
        // cursor. Edge mode keeps its edges so `locate_pick::take` can
        // refuse one by name; Vertex mode stays points only.
        match state.geo_pick {
            GeoPick::Vertex => PickKinds::POINTS,
            _ => PickKinds { points: true, ..mode },
        }
    } else if state.wire_sync.armed {
        // #1171: wire sync points are vertices.
        PickKinds::POINTS
    } else if state.points_pick.is_some() {
        // #555: three points (it arms Vertex mode). A face or an edge
        // picked in another mode still reaches `points_pick::take`,
        // which refuses it by name. #692: a point taker opts in to
        // round-edge centres.
        PickKinds { centres: mode.points, ..mode }
    } else if crate::plane_pick::collecting(state)
        || crate::cylinder_pick::collecting(state)
        || crate::model_align_pick::collecting(state)
        || crate::tilt_face_pick::collecting(state)
        || state.text_pick_collecting()
    {
        PickKinds::FACES
    } else if crate::origin_pick::collecting(state) {
        // #771: the origin point is a vertex.
        PickKinds::POINTS
    } else if let Some(by) = state.axis_pick.as_ref().and_then(|d| d.picking.map(|a| d.by(a))) {
        match by {
            AxisBy::Edge => PickKinds::EDGES,
            AxisBy::Points => PickKinds { centres: true, ..PickKinds::POINTS }, // #692
        }
    } else if crate::wcs_pick::collecting(state) || crate::start_exit_pick::collecting(state) || crate::hole_pick::collecting(state) {
        // #701 / #1448: accept faces, edges and vertices while keeping the
        // toolbar's own pick mode untouched.
        PickKinds { faces: true, edges: true, points: true, centres: false }
    } else if state.boundary_pick.is_some() {
        // #1727: an armed boundary row takes faces AND edges whatever the
        // toolbar's pick mode - in Faces mode it took faces only, so no
        // edge could ever bound the cut.
        PickKinds { faces: true, edges: true, points: false, centres: false }
    } else {
        mode
    };
    Ask { kinds, unit: chain }
}

/// The pick query through a logical-px viewport point: the camera's ray
/// and the pixel radius as world mm (ortho: one scale everywhere;
/// perspective: per unit of depth, so it holds at the silhouette too).
/// `through` follows the viewport's pick-through toggle (#692), off by
/// default: only then can a hidden edge or point be picked. The
/// "Wireframe, see-through" display mode asks for it too (#2636): it draws
/// the hidden edges, so a click takes them.
pub(crate) fn query_at(state: &State, p: [f32; 2], ask: Ask) -> Option<PickQuery> {
    let ([_, y0], [_, y1]) = state.viewport_rect;
    let h = f64::from(y1 - y0);
    let (origin, dir) = ray_at(state, p)?;
    let px = f64::from(ask.px());
    let (projection, radius, radius_per_depth) = match state.cam.projection {
        ProjectionMode::Orthographic => (Projection::Ortho, px * 2.0 * state.cam.ortho_half_height() / h, 0.0),
        // `Camera::ray_through`'s 60-degree vertical field.
        ProjectionMode::Perspective => {
            (Projection::Perspective, 0.0, px * 2.0 * std::f64::consts::FRAC_PI_6.tan() / h)
        }
    };
    let ray = PickRay { origin, dir, projection };
    let through = state.pick_through || state.display.sees_through();
    Some(PickQuery { ray, radius, radius_per_depth, kinds: ask.kinds, through })
}

/// The one pick under a viewport point, and the selection it stands for.
pub(crate) fn feature_at(state: &State, p: [f32; 2], ask: Ask) -> Option<(FeaturePick, Option<FeatureSel>)> {
    let _span = crate::frame_cost::span("view/feature_at");
    let q = query_at(state, p, ask)?;
    // #2173: models beat stock at any depth, so while a locate holds the
    // stock the parts inside it are passed over - else no stock face
    // round a part could ever be picked.
    let past_parts = state.locate_pick.as_ref().is_some_and(|d| d.body == camcraft_app::fixture_locate::LocateBody::Stock);
    // The text form picks the stock even when a model overlaps it on screen.
    let text_stock = state.sketch_ui.text.as_ref().filter(|draft| draft.picking)
        .map(|draft| camcraft_app::setup::stock_entity_name(&state.world, draft.setup.as_deref()));
    pick::pick_selection(&state.world, &q, ask.unit, |name| {
        state.hidden_in_view(name)
            || text_stock.as_deref().is_some_and(|stock| stock != name)
            || (past_parts
                && camcraft_app::model::find_by_name(&state.world, name)
                    .is_some_and(|e| camcraft_app::setup_align::is_part(&state.world, &e)))
    })
}

fn hover_of(pick: &FeaturePick, sel: Option<FeatureSel>) -> HoverHit {
    let facet = match pick.target {
        PickTarget::Face { facet, .. } => facet,
        _ => usize::MAX, // no facet drives an edge or point highlight
    };
    HoverHit { entity: pick.entity.clone(), facet, feature: sel }
}

/// Hover in a feature mode: what a click here would take, or nothing.
pub(crate) fn hover(state: &mut State, p: [f32; 2]) {
    let ask = ask(state, Mods::default());
    state.hover = feature_at(state, p, ask).map(|(pick, sel)| hover_of(&pick, sel));
}

/// Is a setup-page or one-shot picker armed, so a click belongs to it?
fn drafts_collecting(state: &State) -> bool {
    state.text_pick_collecting()
        || crate::start_exit_pick::collecting(state)
        // #6098: the first click toggled the hole; the second keeps it.
        || crate::hole_pick::collecting(state)
        // #5319: the first click placed or suppressed the tab.
        || crate::sheet_tab_pick::collecting(state)
        || state.locate_pick.is_some()
        || state.wire_sync.armed
        || state.points_pick.is_some()
        || crate::wcs_pick::collecting(state)
        || crate::axis_pick::collecting(state)
        || crate::plane_pick::collecting(state)
        || crate::cylinder_pick::collecting(state)
        || crate::model_align_pick::collecting(state)
        || crate::tilt_face_pick::collecting(state)
        || crate::origin_pick::collecting(state)
}

/// The feature a click named, or `None` with the body-only words on the
/// status line (#6366). Only a degenerate facet has no name
/// (`WeldedFace::sel`), so tests call this arm directly.
pub(crate) fn named_or_body_only(state: &mut State, entity: &str, sel: Option<FeatureSel>, noun: &str) -> Option<FeatureSel> {
    if sel.is_none() {
        *state.status = crate::pick_words::body_only(entity, noun);
    }
    sel
}

/// A Face/Edge/Vertex click: resolve it by the one rule, then hand it to
/// whoever collects - in main's order: a fixture locate draft, the
/// three-points plane, a #701 WCS role draft, an axis or plane row, the
/// stray-click hint, a boundary, or the open operation's geometry (edges
/// through the edge pick's click law, faces and points straight into
/// the list).
pub(crate) fn click(state: &mut State, p: [f32; 2], mods: Mods) {
    // #5890: the second click of a double-click upgrades an operation's
    // pick to the tangent faces. Every other picker (plane, locate, axis,
    // ...) took its face on the first click; the second leaves it, and its
    // status line, alone.
    if mods.double && drafts_collecting(state) {
        return;
    }
    // #5319: the tab pick reads the sheet plane under the click, not a
    // feature - a DXF profile has no faces to pick.
    if crate::sheet_tab_pick::collecting(state) {
        crate::sheet_tab_pick::click(state, p);
        return;
    }
    let ask = ask(state, mods);
    let Some((found, mut sel)) = feature_at(state, p, ask) else {
        state.hover = None;
        *state.status = if state.text_pick_collecting() {
            "Click the top face of the stock".into()
        } else {
            format!("no {} under the cursor", ask.noun())
        };
        return;
    };
    // #5890: a plain click took the one face; the second click of a
    // double-click takes the tangent faces round it instead.
    if mods.double
        && let Some(band) = pick::graph_of(&state.world, &found.entity).and_then(|g| pick::tangent_selection(&g, &found))
    {
        sel = Some(band);
    }
    // Mirror the pick in the hover so highlight and click agree.
    state.hover = Some(hover_of(&found, sel.clone()));
    if state.text_pick_collecting() {
        state.take_text_pick(found.at);
        return;
    }
    if crate::start_exit_pick::collecting(state) {
        crate::start_exit_pick::take(state, &found);
        return;
    }
    // #6098: a plain click toggles the one hole under it.
    if crate::hole_pick::collecting(state) {
        crate::hole_pick::take(state, &found);
        return;
    }
    let Some(feature) = named_or_body_only(state, &found.entity, sel, ask.noun()) else {
        return;
    };
    let pick = GeoSel { entity: found.entity, feature };
    if crate::measure_pick::collecting(state) {
        crate::measure_pick::take(state, pick); // #5176: read only, never the selection
        return;
    }
    if state.locate_pick.is_some() {
        crate::locate_pick::take(state, pick); // #561: the locate mates; refuses an edge by name
        return;
    }
    if state.wire_sync.armed {
        crate::wire_sync_pick::take(state, pick); // #1171: refuses a face or an edge by name
        return;
    }
    if state.points_pick.is_some() {
        crate::points_pick::take(state, pick); // #555: refuses a face or an edge by name
        return;
    }
    if crate::wcs_pick::collecting(state) {
        crate::wcs_pick::take(state, pick); // #701: the Setups page's role draft
        return;
    }
    if crate::axis_pick::collecting(state) {
        crate::axis_pick::take(state, pick); // #557
        return;
    }
    if crate::plane_pick::collecting(state) {
        crate::plane_pick::take(state, pick); // #330 / #554
        return;
    }
    if crate::cylinder_pick::collecting(state) {
        crate::cylinder_pick::take(state, pick); // #771
        return;
    }
    if crate::model_align_pick::collecting(state) {
        crate::model_align_pick::take(state, pick); // #4565: the Model page's face
        return;
    }
    if crate::tilt_face_pick::collecting(state) {
        crate::tilt_face_pick::take(state, pick); // #6918: the Tilted plane's face
        return;
    }
    if crate::origin_pick::collecting(state) {
        crate::origin_pick::take(state, pick); // #771
        return;
    }
    if crate::axis_pick::hint_stray(state) {
        return; // #557: the axes rows are open, nothing armed
    }
    let append = mods.command || mods.shift;
    match (&found.target, state.boundary_pick.is_some()) {
        (PickTarget::Point(_), true) => {
            // A point bounds nothing: refused by name, never drafted.
            let what = camcraft_app::pick::geo_label(&state.world, &pick);
            *state.status = format!("{what} is a point - a boundary takes faces or edges");
        }
        (PickTarget::Edge { .. } | PickTarget::SketchChain { .. }, false) => {
            crate::edge_pick::queue_edge_pick(state, pick, mods)
        }
        (_, true) => queue_boundary_pick(state, pick, mods),
        // #7559: Shift adds and removes as the command key does, as in SolidCraft.
        _ if (mods.command || mods.shift) && !mods.double => crate::geo_pick_toggle::toggle_feature_pick(state, pick),
        _ => queue_feature_pick_as(state, pick, append, mods.double),
    }
}
