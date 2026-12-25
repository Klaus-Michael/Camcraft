//! Thread plug (#6374 S5): a pure function on facets that removes a modeled
//! through thread between two flat end faces and closes the hole with a
//! plain bore at a chosen radius. Provenance: our own design notes; the
//! volume check is Pappus' centroid theorem for a screw-symmetric solid, the
//! face fill is ear clipping with hole bridges (Meisters 1975, Eberly 2002).
//!
//! The rule of the plan: current facets = `plug(original, active threads)`.
//! The function never runs on facets that already hold a bore, and it never
//! changes its input. Each refusal names its thread and its cause; a result
//! that fails a post-condition is refused, never returned.

mod checks;
mod crossing;
mod earcut;
mod fill;
#[cfg(not(target_arch = "wasm32"))]
mod find;
mod found;
mod loops;
mod topo;

use crate::geometry::{Point3, Triangle};

/// Bore vertices closer than this to another loop of the end face refuse.
pub const PLUG_CIRCLE_CLEARANCE_MM: f64 = 0.05;
/// A bore under the modeled crest radius by more than this refuses.
pub const PLUG_RADIUS_TOL_MM: f64 = 0.02;
/// End-face vertices off their plane by more than this refuse.
pub const PLUG_PLANE_TOL_MM: f64 = 0.001;
/// An end-face facet normal off the thread axis by more than this refuses.
pub const PLUG_END_SQUARE_DEG: f64 = 0.5;
/// Default chord tolerance of the bore polygon (the import's chord).
pub const PLUG_DEFAULT_CHORD_MM: f64 = 0.01;
/// Fewest and most sides of a bore polygon.
pub const PLUG_MIN_SEGMENTS: usize = 12;
pub const PLUG_MAX_SEGMENTS: usize = 1024;
/// The relative part of the volume window (plan 6.6: 2 %).
pub const PLUG_VOLUME_REL_TOL: f64 = 0.02;
/// Default of the most boundary vertices of one end face that the fill
/// takes (the fill is quadratic in them).
pub const PLUG_MAX_FACE_VERTICES: usize = 8192;
/// The largest chord the options take: the chord widens the radius check
/// and the volume window, so a large one would weaken both.
pub const PLUG_MAX_CHORD_MM: f64 = 0.1;
/// The largest pitch a plug thread takes (ISO 261 ends at 6 mm).
pub const PLUG_MAX_PITCH_MM: f64 = 10.0;
/// The bounding box of the result may move by this much at most.
pub const PLUG_BOUNDS_TOL_MM: f64 = 1e-9;
/// A new facet must have at least this area (no sliver, no zero area).
pub const PLUG_MIN_FACET_AREA_MM2: f64 = 1e-9;

/// One thread to plug, in the frame of the facets. The numbers are the
/// detector's measurements (`find::from_find` fills them from a find).
#[derive(Debug, Clone, PartialEq)]
pub struct PlugThread {
    /// The find id; the result is the same for any order of the set.
    pub id: u32,
    pub axis_origin: Point3,
    /// The axis direction; it need not be of unit length.
    pub axis_dir: Point3,
    /// The extent along the unit axis, measured from `axis_origin`.
    pub bottom: f64,
    pub top: f64,
    /// The modeled crest (minor) and root (major) radii.
    pub crest_radius: f64,
    pub root_radius: f64,
    pub pitch: f64,
    /// The axial widths of the root flat and of the crest flat.
    pub root_width: f64,
    pub crest_width: f64,
    /// The radius of the bore that is built (the tap drill / 2).
    pub bore_radius: f64,
    /// Indices into the original facets: the crest, root and flank facets.
    pub thread_facets: Vec<usize>,
    /// Indices into the original facets: the facets of both end faces.
    pub end_facets: Vec<usize>,
}

/// Options of one plug run.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlugOptions {
    /// The largest distance of a bore polygon side from the true circle,
    /// over 0 and at most `PLUG_MAX_CHORD_MM`.
    pub chord_mm: f64,
    /// The most boundary vertices of one end face that the fill takes.
    pub max_face_vertices: usize,
}

impl Default for PlugOptions {
    fn default() -> Self {
        PlugOptions { chord_mm: PLUG_DEFAULT_CHORD_MM, max_face_vertices: PLUG_MAX_FACE_VERTICES }
    }
}

/// The plugged facets.
#[derive(Debug, Clone, PartialEq)]
pub struct Plugged {
    /// The kept original facets in their order, then the new facets.
    pub facets: Vec<Triangle>,
    /// For each original facet, its index in `facets`, or `None` if removed.
    pub map: Vec<Option<usize>>,
    /// Per thread (sorted by id): the id and the sides of its bore polygon.
    pub bores: Vec<(u32, usize)>,
}

/// Why a plug was refused.
#[derive(Debug, Clone, PartialEq)]
pub enum PlugCause {
    /// A thread end is a floor, a bore or a step (plan slice S15).
    BlindEnd,
    /// A thread end is a coaxial cone: a chamfer or a countersink (S16).
    ConeEntry,
    /// Another feature cuts the thread; only a solid boolean can close it.
    CutByFeature,
    /// A thread end is not a flat face square to the axis.
    EndNotBuildable,
    /// The find carries a cause that the geometry cannot prove (forced
    /// path, plan slice S13).
    NotVerified(&'static str),
    /// The find has no measured profile.
    ProfileUnread,
    /// A measurement or option is not a finite, valid number.
    BadNumber(&'static str),
    /// The bore is under the modeled crest radius.
    BoreBelowCrest,
    /// The bore reaches the modeled root radius.
    BoreAtRoot,
    /// Two threads of the set have the same id.
    DuplicateId,
    /// A facet index is outside the facets.
    FacetOutOfRange,
    /// A facet is in two threads, or is a thread facet and an end facet.
    FacetShared,
    /// A thread has no thread facets or no end facets.
    NoFacets,
    /// The original facets are not one closed, consistently wound surface.
    InputNotClosed,
    /// An end face is not flat, or not square to the thread axis.
    EndNotSquare,
    /// No boundary loop of the end faces meets the thread at an end.
    EndLoopMissing,
    /// More than one loop meets the thread at an end, or a loop meets two
    /// threads.
    EndLoopAmbiguous,
    /// A vertex of an end face is used by two of its boundary loops.
    PinchVertex,
    /// The bore circle crosses, or comes too near to, another loop.
    CircleNearLoop,
    /// An end face has more boundary vertices than the fill takes.
    FaceTooLarge,
    /// The end face could not be filled again.
    FillFailed,
    /// Post-condition: the result is not closed and consistently wound.
    PostNotClosed,
    /// Post-condition: a new facet is a sliver or has no area.
    PostDegenerate,
    /// Post-condition: a new vertex lies inside the bore radius.
    PostRadius,
    /// Post-condition: a kept facet differs from the original.
    PostLocality,
    /// Post-condition: the bounding box moved.
    PostBounds,
    /// Post-condition: a new facet crosses another face of the model.
    PostCrossing,
    /// Post-condition: the volume change is outside its window.
    PostVolume { expected: f64, got: f64 },
}

impl std::fmt::Display for PlugCause {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        use PlugCause::*;
        match self {
            BlindEnd => write!(f, "blind thread, not built yet"),
            ConeEntry => write!(f, "cone entry, not built yet"),
            CutByFeature => write!(f, "cut by another feature"),
            EndNotBuildable => write!(f, "thread end cannot be built"),
            NotVerified(why) => write!(f, "not verified: {why}"),
            ProfileUnread => write!(f, "thread profile not measured"),
            BadNumber(what) => write!(f, "invalid value: {what}"),
            BoreBelowCrest => write!(f, "bore is under the modeled crest"),
            BoreAtRoot => write!(f, "bore reaches the modeled root"),
            DuplicateId => write!(f, "thread id given twice"),
            FacetOutOfRange => write!(f, "facet index outside the model"),
            FacetShared => write!(f, "facet belongs to two parts of the set"),
            NoFacets => write!(f, "thread has no facets"),
            InputNotClosed => write!(f, "model is not a closed surface"),
            EndNotSquare => write!(f, "end face is not flat and square to the axis"),
            EndLoopMissing => write!(f, "no end-face loop at the thread end"),
            EndLoopAmbiguous => write!(f, "end-face loop is ambiguous"),
            PinchVertex => write!(f, "end face has a pinch vertex"),
            CircleNearLoop => write!(f, "bore circle is too near another loop"),
            FaceTooLarge => write!(f, "end face is too large to fill"),
            FillFailed => write!(f, "end face fill failed"),
            PostNotClosed => write!(f, "replacement failed its check: not closed"),
            PostDegenerate => write!(f, "replacement failed its check: degenerate facet"),
            PostRadius => write!(f, "replacement failed its check: radius"),
            PostLocality => write!(f, "replacement failed its check: locality"),
            PostBounds => write!(f, "replacement failed its check: bounds"),
            PostCrossing => write!(f, "the bore would cross another face of the model"),
            PostVolume { expected, got } => {
                write!(f, "replacement failed its check: volume change {got:.4} mm3, expected {expected:.4} mm3")
            }
        }
    }
}

/// A refusal: the thread (none for the whole input) and the cause.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
#[error("thread plug refused{}: {cause}", .thread.map(|t| format!(" (thread {t})")).unwrap_or_default())]
pub struct PlugError {
    pub thread: Option<u32>,
    pub cause: PlugCause,
}

impl PlugError {
    pub(crate) fn of(thread: u32, cause: PlugCause) -> Self {
        PlugError { thread: Some(thread), cause }
    }
    pub(crate) fn all(cause: PlugCause) -> Self {
        PlugError { thread: None, cause }
    }
}

pub use checks::{expected_volume_change, volume_window};
pub use crossing::crossing;
#[cfg(not(target_arch = "wasm32"))]
pub use find::from_find;
pub use found::from_found;

/// The sides of the bore polygon of radius `r` for the chord `chord_mm`.
/// `None` when either number is not finite and positive.
pub fn bore_segments(r: f64, chord_mm: f64) -> Option<usize> {
    if !(r.is_finite() && r > 0.0 && chord_mm.is_finite() && chord_mm > 0.0) {
        return None;
    }
    let c = (1.0 - (chord_mm / r).min(1.0)).clamp(-1.0, 1.0).acos();
    if !(c.is_finite() && c > 0.0) {
        return Some(PLUG_MAX_SEGMENTS);
    }
    let n = (std::f64::consts::PI / c).ceil();
    let n = if n.is_finite() { n.min(PLUG_MAX_SEGMENTS as f64) as usize } else { PLUG_MAX_SEGMENTS };
    Some(n.clamp(PLUG_MIN_SEGMENTS, PLUG_MAX_SEGMENTS))
}

/// Plug `threads` in `original`. An empty set gives the original facets,
/// bit for bit. On a refusal nothing is returned but the cause.
pub fn plug(original: &[Triangle], threads: &[PlugThread], opts: PlugOptions) -> Result<Plugged, PlugError> {
    if threads.is_empty() {
        return Ok(Plugged {
            facets: original.to_vec(),
            map: (0..original.len()).map(Some).collect(),
            bores: Vec::new(),
        });
    }
    let mut set: Vec<&PlugThread> = threads.iter().collect();
    set.sort_by_key(|t| t.id);
    let set = loops::validate(original, &set, opts)?;
    let topo = topo::Topo::index(original)?;
    let built = loops::build(original, &topo, &set, opts)?;
    checks::post(original, &set, &built, opts)?;
    Ok(built)
}

/// Run the post-conditions of `plug` on a result: closed, no vertex inside
/// a bore, kept facets bit-identical, bounds held, volume in its window, and no
/// new facet through another face.
pub fn verify(original: &[Triangle], threads: &[PlugThread], plugged: &Plugged, opts: PlugOptions) -> Result<(), PlugError> {
    let mut set: Vec<&PlugThread> = threads.iter().collect();
    set.sort_by_key(|t| t.id);
    let set = loops::validate(original, &set, opts)?;
    checks::post(original, &set, plugged, opts)
}
