//! The thread mill's region and solid-law grant inputs (#1071): each declared hole's rim moved out to the thread's major circle, and the bores the solid law excuses - our own reading of the ISO 724 minor/major relation the generator cites (`machining2d::thread_mill`); no vendor material consulted.

use super::material_source::{disk_loop, rim_is};
use super::*;

/// A thread mill's region with each hole's rim moved out to the thread's
/// MAJOR circle (#1071): the declared hole is the minor cylinder, and the
/// helix runs `depth` past it by design (`machining2d::thread_mill`), so
/// the circle the gouge law must hold a matched cutter to is the minor
/// circle grown by the thread depth. Any loop that is a hole's minor rim
/// (ours, or the model's own for a through hole) gives way to it; every
/// other wall stays as it was.
///
/// The minor circle is the declared one, unless the model's own rim loop
/// stands nearer the declared centre (PR #1099 review): then the major
/// circle is grown from that loop's nearest point - an edge's middle, not
/// only its vertices (PR #1099 third review: a D-bore's flat or a coarse
/// polygon's side dips inside the circle its corners stand on) - so a
/// declared hole wider than, or off the centre of, the model's own rim is
/// held to the model's major circle, not its own. On a reduced-fidelity model the rim
/// moves by exactly `depth` with no excess term: the containment solid law
/// (whose allowance reads the excess) is the backstop there.
///
/// A declared wire thread insert (`insert`, its nominal radius;
/// `verify::thread_bore`'s module doc) adds one reading: a loop that is
/// the hole's rim on the insert's NOMINAL circle - every vertex on that
/// circle's band (`rim_is`) and its nearest point too - is the insert's
/// prep bore, and gives way to the DECLARED major circle, shifted in by
/// as much as the rim stands under the nominal (never out past it), as
/// `verify::thread_bore` reads it. Any other loop keeps the reading
/// above, so a nominal that is not the model's wall grants nothing more.
///
/// A hole whose callout states its bore (#6374, `walls`) has its model rim on
/// that bore, which can be further out than the band of `rim_is` (6.152 over
/// 5.998 mm for 9/16-12 UNC). Such a loop gives way too, each vertex within the
/// solid law's tessellation allowance of the bore. The major circle stays the
/// declared one, moved in by as much as the loop stands inside the bore. A
/// loop on a stated bore is read this way before an insert's nominal is tried.
pub(super) fn major_rims(region: Region, holes: &[Hole], depth: f64, insert: Option<f64>, walls: &crate::thread_callout_ops::ThreadWalls) -> Result<Region, GenError> {
    if holes.is_empty() {
        return Ok(region);
    }
    if !(depth.is_finite() && depth >= 0.0) {
        return Err(GenError::Invalid(format!("thread depth {depth} is not a length")));
    }
    let mut minor: Vec<f64> = holes.iter().map(|h| h.radius).collect();
    let mut loops: Vec<Loop> = Vec::new();
    let nominal = insert.filter(|n| n.is_finite() && *n > 0.0);
    for l in region.loops() {
        let mut theirs = false;
        for (k, h) in holes.iter().enumerate() {
            let bore = walls.under(h).filter(|w| stands_on(l, *h, *w));
            if bore.is_none()
                && let Some(n) = nominal.filter(|n| *n <= h.radius)
                && rim_is(l, Hole { radius: n, ..*h })
                && (loop_nearest(l, h.xy).0 - n).abs() <= (0.02 * n).max(0.1)
            {
                // The insert's prep bore: the declared major, moved in by
                // as much as the rim's credited point stands under the
                // nominal (the same credit as the minor-wall reading).
                theirs = true;
                let (edge, vertex) = loop_nearest(l, h.xy);
                let near = edge + (vertex - edge).clamp(0.0, crate::verify::CHORD_CREDIT);
                if let Some(m) = minor.get_mut(k) {
                    *m = m.min(near + h.radius - n);
                }
                continue;
            }
            if bore.is_some() || rim_is(l, *h) {
                theirs = true;
                // The loop's nearest point (a chord's middle), credited
                // at most the solid law's tessellation allowance toward
                // its nearest vertex: our own inscribed rim and a fine
                // model rim read the declared circle, a flat where it
                // stands (the same reading as `verify::thread_bore`).
                let (edge, vertex) = loop_nearest(l, h.xy);
                let near = edge + (vertex - edge).clamp(0.0, crate::verify::CHORD_CREDIT);
                let near = bore.map_or(near, |w| h.radius + near - w);
                if let Some(m) = minor.get_mut(k) {
                    *m = m.min(near);
                }
            }
        }
        if !theirs {
            loops.push(l.clone());
        }
    }
    for (h, r) in holes.iter().zip(minor) {
        loops.push(disk_loop(h.xy, r + depth)?);
    }
    Ok(Region::new(loops)?)
}

/// Whether `l` is the rim of a bore of radius `wall` about `h`.
fn stands_on(l: &Loop, h: Hole, wall: f64) -> bool {
    let pts = l.points();
    pts.len() >= 8 && pts.iter().all(|p| ((p.x - h.xy.x).hypot(p.y - h.xy.y) - wall).abs() <= crate::verify::CHORD_CREDIT)
}

/// The plan distance from `c` to loop `l`'s nearest point - over its
/// edges, the closing one included, so a chord between two on-circle
/// vertices reads its sagitta - and to its nearest vertex. Non-finite
/// points read as zero, which shrinks the major circle (convicts) rather
/// than growing it.
fn loop_nearest(l: &Loop, c: Point2) -> (f64, f64) {
    let pts = l.points();
    let n = pts.len();
    let (mut edge, mut vertex) = (f64::INFINITY, f64::INFINITY);
    for i in 0..n {
        let (Some(a), Some(b)) = (pts.get(i), pts.get((i + 1) % n)) else { continue };
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let dd = dx * dx + dy * dy;
        let t = if dd > f64::EPSILON { (((c.x - a.x) * dx + (c.y - a.y) * dy) / dd).clamp(0.0, 1.0) } else { 0.0 };
        let d = (a.x + t * dx - c.x).hypot(a.y + t * dy - c.y);
        let v = (a.x - c.x).hypot(a.y - c.y);
        edge = if d.is_finite() { edge.min(d) } else { 0.0 };
        vertex = if v.is_finite() { vertex.min(v) } else { 0.0 };
    }
    (edge, vertex)
}

/// The holes a thread mill threads, as the solid law's grant reads them
/// (#1071): each declared (minor) circle and the major circle its helix
/// is cut to. Empty for every other kind, and for a pitch that is not a
/// length (the Thread arm refuses that before any path). The major
/// circle stands the internal depth of the mill's `form` out (#987): the
/// depth the ride cuts to, so the grant is never wider than the cut.
pub(super) fn thread_bores(params: &OpParams, pitch: f64, form: crate::machining2d::ThreadForm) -> Vec<crate::verify::ThreadBore> {
    let OpParams::Thread { holes, passes, insert, external, .. } = params else { return Vec::new() };
    if !(pitch.is_finite() && pitch > 0.0) {
        return Vec::new();
    }
    let depth = form.depth(pitch, false) - passes.allowance;
    // The door bounds the declaration; a file edited by hand is read
    // again here, so an out-of-band insert grants nothing.
    let insert = insert.filter(|i| i.refusal(pitch, form, *external, holes).is_none());
    holes
        .iter()
        .map(|h| crate::verify::ThreadBore {
            xy: h.xy,
            minor: h.radius,
            major: h.radius + depth,
            top: h.entry_z,
            exit: h.through.then_some(h.floor_z),
            opening_floor: (!h.through).then_some(h.floor_z),
            wall: None, // `thread_callout_ops::ThreadWalls` states it
            insert: insert.map(|i| i.nominal_radius()),
        })
        .collect()
}

/// [`major_rims`] in the generation frame: a WCS yaw turns the holes of a job, so the stated
/// bores turn with them (#6374). `yaw` is the carry that the job made, if any.
pub(super) fn major_rims_in_gen(
    region: Region,
    holes: &[Hole],
    depth: f64,
    insert: Option<f64>,
    walls: &crate::thread_callout_ops::ThreadWalls,
    yaw: Option<super::wcs_yaw::WcsYaw>,
) -> Result<Region, GenError> {
    match yaw {
        Some(yw) => major_rims(region, holes, depth, insert, &walls.turned(|p| yw.enter_xy(p))),
        None => major_rims(region, holes, depth, insert, walls),
    }
}

/// The wire-insert bores the program sim credits for an internal Thread
/// `params` that declares an insert the door passes
/// ([`super::ThreadInsert::refusal`]), on an upright op: per hole, the
/// insert's nominal radius the model draws, the major circle the thread
/// is cut to (the solid law's own [`thread_bores`] reading),
/// the entry, and the deepest the cutter goes - a blind hole's floor, or
/// a through hole's exit less its run-out (#1557: the stated
/// break-through, else one pitch). Empty for every other op.
#[must_use]
pub fn insert_bores(tool: &crate::tools::Tool, params: &OpParams) -> Vec<camcraft_sim::stock_sim::InsertBore> {
    let OpParams::Thread { holes, pitch, external: false, insert: Some(insert), passes, break_through, .. } = params else {
        return Vec::new();
    };
    if params.tilt().is_some() || !camcraft_tools::thread_mill::is_thread_mill(tool.kind) {
        return Vec::new();
    }
    let Ok(p) = camcraft_tools::thread_mill::resolve_pitch(tool, *pitch) else { return Vec::new() };
    if insert.refusal(p, tool.thread_form, false, holes).is_some() {
        return Vec::new();
    }
    let depth = tool.thread_form.depth(p, false) - passes.allowance;
    holes
        .iter()
        .map(|h| camcraft_sim::stock_sim::InsertBore {
            x: h.xy.x,
            y: h.xy.y,
            nominal: insert.nominal_radius(),
            major: h.radius + depth,
            top: h.entry_z,
            floor: if h.through { h.floor_z - break_through.unwrap_or(p) } else { h.floor_z },
        })
        .collect()
}

#[cfg(test)]
#[path = "thread_walls_tests.rs"]
mod wall_tests;

#[cfg(test)]
#[path = "thread_walls_pick_tests.rs"]
mod pick_tests;

#[cfg(test)]
mod insert_tests {
    use super::*;

    /// A synthetic M3 x 0.5 wire-insert bore: the STI minor r 1.5648, the
    /// insert's nominal r 1.5, the thread depth 0.2706.
    fn sti_hole() -> Hole {
        Hole { xy: Point2::new(0.0, 0.0), radius: 1.5648, entry_z: 0.0, floor_z: -8.0, through: false, stepped: false }
    }

    /// The radius of the crest circle `major_rims` draws for a model rim
    /// drawn at `model`, the r 1.5 insert declared.
    fn crest(model: f64) -> f64 {
        let region = Region::new(vec![disk_loop(Point2::new(0.0, 0.0), model).expect("rim")]).expect("region");
        let out = major_rims(region, &[sti_hole()], 0.2706, Some(1.5), &Default::default()).expect("rims");
        out.loops().iter().flat_map(|l| l.points().iter().map(|p| p.x.hypot(p.y))).fold(0.0, f64::max)
    }

    #[test]
    fn a_rim_under_the_nominal_moves_the_declared_major_in_with_it() {
        // On the nominal: the declared major (1.5648 + 0.2706).
        assert!((crest(1.5) - 1.8354).abs() <= 0.005, "{}", crest(1.5));
        // Drawn 0.08 under it: the crest moves in by the same 0.08.
        assert!((crest(1.42) - 1.7554).abs() <= 0.005, "{}", crest(1.42));
        // Drawn over it: never past the declared major.
        assert!(crest(1.56) <= 1.8354 + 1e-6, "{}", crest(1.56));
    }
}
