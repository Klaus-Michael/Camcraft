//! The f32 cell cut (#2626, GPU stock sim S1): the CPU twin of the
//! per-cell removal kernel that a compute shader runs, in single
//! precision, on tile-relative coordinates.
//!
//! Provenance: the swept-solid distance laws of `field_cut` /
//! `field_sweep` (capsule closed form, upright flat cylinder in the
//! (rho, z) half-plane, golden section on a convex 1-D minimum),
//! re-stated in IEEE-754 single precision; the order-preserving
//! float-to-unsigned key is the standard radix-sort transform (flip
//! all bits of a negative, the sign bit of a positive). Nothing from
//! vendor binaries.
//!
//! ## The laws here
//!
//! - **Tile-relative.** Every coordinate the kernel sees is a world
//!   value minus the origin of its brick (`BRICK` cells a side),
//!   formed in f64 and rounded once to f32. A cell center is
//!   `(local + 0.5) * cell` with `local` in `0..BRICK`, so the f32
//!   values stay near the tile and the rounding scales with the move's
//!   reach from it, not with the world position.
//! - **Never more removal than the f64 law.** The kernel adds a
//!   margin to every distance before it claims: `TWIN_ULPS` f32
//!   epsilons of the tile's coordinate scale, plus the f64 golden
//!   section's own bracket on the path that uses it. The f32 cut is
//!   therefore never above the f64 cut; it sits below it by at most
//!   about twice that margin (`stock_cut_twin` pins both sides).
//! - **The max law on ordered keys.** A claim is `min(-phi, cap)`,
//!   written as `ordered_bits` and folded with an unsigned max - the
//!   one atomic a GPU has for this. The key keeps the order of every
//!   non-NaN f32, so the max of keys is the key of the max, and the
//!   fold commutes: any move order answers bit for bit the same.
//! - **No NaN is claimed.** A non-finite distance claims nothing.

use super::field::BRICK;
use super::field_blade::LatheProfile;
use super::field_lathe::LatheAxis;

/// Rounding slack of the f32 distance, in f32 epsilons of the tile
/// scale: the endpoints round once (half an ulp each), and the
/// longest path (the flat's hypot of positive parts after a golden
/// section) takes about a dozen roundings. 32 covers both with room.
pub const TWIN_ULPS: f32 = 32.0;

/// The extra slack of a tilted pose (#2628 S4), in f32 epsilons of the
/// tile scale: the axis projection (a dot product and a scaled
/// subtraction, about six roundings) and the axis's own rounding.
pub const TWIN_TILT_ULPS: f32 = 16.0;

/// The f64 golden section's final bracket, as a fraction of the path
/// length (`field_sweep::GS_RESIDUAL`): the f64 distance on that path
/// may read this much above the truth, so the twin's margin holds it.
const GS_RESIDUAL: f64 = 1e-6;

/// The tool of one twin chord (#2628: the tools of `field_sweep` the
/// kernel cuts; a form crown past [`LATHE_HULL_MAX`] refuses by name in
/// `twin_work`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TwinTool {
    /// Ball nose of radius `r`; the chord is the ball's CENTER path.
    Ball { r: f64 },
    /// Upright flat end mill: disc of `r`, flank `flank` up +Z; the
    /// chord is the TIP path.
    Flat { r: f64, flank: f64 },
    /// Taper (V-bit, chamfer mill): cone of top radius `r` with its
    /// apex at the tip, `cot` its half angle's cotangent; TIP path.
    Taper { r: f64, cot: f64 },
    /// Twist drill: the taper's cone to `r`, then a flute of `r` up to
    /// `flank`; TIP path.
    Drill { r: f64, cot: f64, flank: f64 },
    /// Bull nose: radius `r`, corner radius `corner`, flank `flank`;
    /// TIP path.
    Bull { r: f64, corner: f64, flank: f64 },
    /// Ball nose with a shank of `shank` above its center; CENTER path.
    Shanked { r: f64, shank: f64 },
    /// Dovetail head of an undercut cutter (`field_dove`): widest
    /// radius `r` at `corner` above the tip, narrowing by `cot` per mm
    /// up to `flank`; TIP path. Every move takes the golden section, as
    /// the f64 sweep does for it (no closed form there to mirror).
    Dove { r: f64, cot: f64, corner: f64, flank: f64 },
    /// A turning insert or blade (`field_lathe`): `profile`'s meridian
    /// footprint revolved about `axis`; the chord is the move's point
    /// (the nose centre, a blade's tip). See `cut_twin_lathe`.
    Lathe { profile: LatheProfile, axis: LatheAxis },
}

/// The most vertices of a turning chord's swept hull the kernel item
/// holds (a blade's 8, a thread's 10).
pub const LATHE_HULL_MAX: usize = 10;

/// The kernel's code of each tool (`TileChord::kind`, the WGSL `kind`).
pub const KIND_FLAT: u32 = 0;
pub const KIND_BALL: u32 = 1;
pub const KIND_TAPER: u32 = 2;
pub const KIND_DRILL: u32 = 3;
pub const KIND_BULL: u32 = 4;
pub const KIND_SHANKED: u32 = 5;
pub const KIND_DOVE: u32 = 6;
pub const KIND_LATHE: u32 = 7;

/// One linear chord in world coordinates (f64), as the CPU uploads it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TwinChord {
    pub a: [f64; 3],
    pub b: [f64; 3],
    pub tool: TwinTool,
    /// Extra claim margin (#2628): `0` for a straight move; for a chord
    /// that stands for a piece of an XY arc, the bound of
    /// `field_arc::arc_twin_chords` (the sagitta and a far smaller
    /// along-chord term): every pose of the piece lies within it of a
    /// chord pose, so a claim shrunk by it keeps the twin's removal
    /// under the true arc's.
    pub extra: f64,
    /// The tool axis, a unit vector from tip to shank (#2628 S4): `+Z`
    /// for an upright move, the move's pose stamp otherwise.
    pub axis: [f64; 3],
}

/// One chord as the kernel reads it inside one tile: f32, relative to
/// the tile origin, with its claim margin.
#[derive(Clone, Copy, Debug)]
pub struct TileChord {
    pub a: [f32; 3],
    pub b: [f32; 3],
    pub r: f32,
    /// Flank length (flat, drill, bull, dovetail); `0` for the others.
    pub flank: f32,
    /// One of the `KIND_*` codes.
    pub kind: u32,
    /// Cotangent of the half angle (taper, drill), the dovetail's flank
    /// slope; `0` otherwise.
    pub cot: f32,
    /// Corner radius (bull, dovetail); `0` otherwise.
    pub corner: f32,
    /// Shank length above the center (shanked ball); `0` otherwise.
    pub shank: f32,
    pub margin: f32,
    /// The unit tool axis (#2628 S4); exactly `[0, 0, 1]` upright,
    /// which keeps the upright laws bit for bit. A turning chord's
    /// spindle direction (its `a` is then the spindle's point nearest
    /// the tile).
    pub axis: [f32; 3],
    /// A turning chord's swept hull in (radius, station) about `a`
    /// (`cut_twin_lathe`); unused (zero) for every other tool.
    pub hull: [[f32; 2]; LATHE_HULL_MAX],
    /// How many of `hull` are vertices; `0` for every other tool.
    pub hull_n: u32,
}

/// The upright axis, as the kernel tests it.
pub const UP32: [f32; 3] = [0.0, 0.0, 1.0];

impl TileChord {
    /// The chord seen from the tile whose world origin is `origin`.
    #[must_use]
    pub fn of(ch: &TwinChord, origin: [f64; 3], cell: f64) -> TileChord {
        if let TwinTool::Lathe { profile, axis } = &ch.tool {
            return super::cut_twin_lathe::lathe_tile(ch, profile, axis, origin, cell);
        }
        let rel = |p: [f64; 3]| [p[0] - origin[0], p[1] - origin[1], p[2] - origin[2]];
        let (ra, rb) = (rel(ch.a), rel(ch.b));
        // (kind, r, flank, cot, corner, shank, and whether a golden
        // section can answer: its bracket joins the margin)
        let (kind, r, flank, cot, corner, shank, searched) = match ch.tool {
            TwinTool::Ball { r } => (KIND_BALL, r, 0.0, 0.0, 0.0, 0.0, false),
            TwinTool::Flat { r, flank } => (KIND_FLAT, r, flank, 0.0, 0.0, 0.0, true),
            TwinTool::Taper { r, cot } => (KIND_TAPER, r, 0.0, cot, 0.0, 0.0, true),
            TwinTool::Drill { r, cot, flank } => (KIND_DRILL, r, flank, cot, 0.0, 0.0, true),
            TwinTool::Bull { r, corner, flank } => (KIND_BULL, r, flank, 0.0, corner, 0.0, true),
            TwinTool::Shanked { r, shank } => (KIND_SHANKED, r, 0.0, 0.0, 0.0, shank, false),
            TwinTool::Dove { r, cot, corner, flank } => (KIND_DOVE, r, flank, cot, corner, 0.0, true),
            // (the turning chord returned above)
            TwinTool::Lathe { .. } => (KIND_LATHE, 0.0, 0.0, 0.0, 0.0, 0.0, false),
        };
        // the tool's own reach: the drill's cone may stand above its
        // flank, the taper's top is r * cot up
        let height = flank.max(r * cot).max(shank);
        let reach = ra.iter().chain(rb.iter()).fold(0.0f64, |m, v| m.max(v.abs()));
        let scale = reach + r + height + f64::from(BRICK) * cell;
        let mut margin = f64::from(TWIN_ULPS) * f64::from(f32::EPSILON) * scale + ch.extra.max(0.0);
        let axis = ch.axis.map(|v| v as f32);
        if axis != UP32 {
            // a tilted pose reads `zl = v . u` and `v - zl u`: a few more
            // roundings of the tile scale, and the f32 axis is unit only
            // to half an ulp per component
            margin += f64::from(TWIN_TILT_ULPS) * f64::from(f32::EPSILON) * scale;
        }
        if searched {
            let d = [rb[0] - ra[0], rb[1] - ra[1], rb[2] - ra[2]];
            margin += (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() * GS_RESIDUAL;
        }
        let f = |p: [f64; 3]| [p[0] as f32, p[1] as f32, p[2] as f32];
        TileChord {
            a: f(ra),
            b: f(rb),
            r: r as f32,
            flank: flank as f32,
            kind,
            cot: cot as f32,
            corner: corner as f32,
            shank: shank as f32,
            // rounded UP so the margin never shrinks in the cast
            margin: (margin as f32) * (1.0 + f32::EPSILON),
            axis,
            hull: [[0.0; 2]; LATHE_HULL_MAX],
            hull_n: 0,
        }
    }
}

/// The cell cut at tile-relative center `q`: `Some(min(-phi, cap))`
/// when the biased distance `phi` is under `cap`, `None` otherwise
/// (the f64 claim's two rejects) and for any non-finite value.
#[must_use]
pub fn cell_cut(tc: &TileChord, q: [f32; 3], cap: f32) -> Option<f32> {
    let d = match tc.kind {
        KIND_BALL => super::cut_twin_dist::ball_dist(tc, q),
        KIND_SHANKED => super::cut_twin_dist::shanked_dist(tc, q),
        KIND_LATHE => super::cut_twin_lathe::lathe_dist(tc, q),
        _ => super::cut_twin_dist::swept_dist(tc, q),
    };
    let phi = d + tc.margin;
    if !phi.is_finite() || phi >= cap {
        return None;
    }
    Some((-phi).min(cap))
}

/// The order-preserving key of an f32: for any two non-NaN values,
/// `x < y` gives `ordered_bits(x) < ordered_bits(y)` (`-0.0` sorts
/// just under `+0.0`). A negative flips every bit; a positive sets
/// the sign bit.
#[must_use]
pub fn ordered_bits(v: f32) -> u32 {
    let b = v.to_bits();
    if b & 0x8000_0000 != 0 {
        !b
    } else {
        b | 0x8000_0000
    }
}

/// The inverse of [`ordered_bits`].
#[must_use]
pub fn from_ordered_bits(u: u32) -> f32 {
    if u & 0x8000_0000 != 0 {
        f32::from_bits(u & 0x7fff_ffff)
    } else {
        f32::from_bits(!u)
    }
}
