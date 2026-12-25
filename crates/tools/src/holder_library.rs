//! The built-in holder library (#793, #792): steep-taper holders - BT30
//! and BT40 (JIS B 6339 / MAS 403 BT), CAT40 (ASME B5.50) - in ER collet
//! chuck (ISO 15488 / DIN 6499 collets and nuts) and Weldon side-lock
//! (DIN 1835 form B / DIN 6359 bores) versions, plus standalone
//! (straight-shank) ER11-ER40 collet chucks (ER50 on the 40 and 50
//! tapers only), plus the Tormach TTS
//! straight-shank holders (#794, `holder_library_tts.rs`), plus the HSK
//! (`holder_library_hsk.rs`) and DIN 69871 SK / router ISO30
//! (`holder_library_din.rs`) holders, the BT50 / CAT50 tapers
//! (`holder_library_fifty.rs`), CAT30 (`holder_library_cat30.rs`) and the DIN 69882-8 shrink-fit chucks
//! on the tapers (`holder_library_shrink.rs`) (#3919), each drawn as a spun
//! profile (#93) the tool editor drops into a tool's holder. Specced
//! from the published standards' dimension tables (the numbers and
//! their sources are recorded in docs/decisions/793-taper-holders.md
//! and docs/decisions/792-er-collets.md); the outlines are our own
//! typical, conservative bodies, not any vendor's model.
//!
//! The laws here:
//! - **Never smaller than the steel.** The flange is drawn as a full
//!   cylinder at its outside diameter (the 60-degree gripper groove and
//!   the drive slots are enveloped, never cut away), the nut at its
//!   outside diameter over its whole length, and the chuck body as wide
//!   as its nut. The body-to-flange transition many holders flare
//!   through is enveloped by a 45-degree cone from the body out to the
//!   flange, ending at the flange's front face ([`FLARE`]); a Weldon
//!   body is drawn [`WELDON_SCREW`] wider than its catalog diameter for
//!   the clamp screw's head.
//! - **The profile stops at the gauge line.** The taper inside the
//!   spindle is never in reach of the work; the spindle housing the
//!   stack laws judge rides on the profile's top, which is the gauge
//!   line - where the spindle face is. A standalone chuck's gauge line
//!   is its body's back face, where its straight shank goes into the
//!   spindle or adapter.
//! - **Refusals by name**: an unknown entry, a gauge length too short
//!   to hold the nut and flange, a shank the collet or bore cannot
//!   take, a non-finite or negative number.

use crate::spun::SpunPoint;

/// One spindle mount: what stands between the gauge line and the tool
/// (mm). A steep taper (its V-flange), or a straight-shank system's
/// locating collar (TTS, #794: no standoff, the collar's top face is
/// the gauge line).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Taper {
    pub name: &'static str,
    /// What the editor calls the ring below the gauge line: "flange"
    /// or "collar".
    pub ring: &'static str,
    /// The taper's diameter at the gauge line.
    pub gauge_d: f64,
    /// The V-flange's outside diameter.
    pub flange_d: f64,
    /// From the gauge line to the flange's back (spindle-side) face.
    pub standoff: f64,
    /// The flange's thickness along the axis.
    pub flange_t: f64,
}

impl Taper {
    /// From the gauge line to the flange's front (tool-side) face.
    #[must_use]
    pub fn front_face(&self) -> f64 {
        self.standoff + self.flange_t
    }

    /// Enclose the exposed cone at its widest end, next to the flange.
    #[must_use]
    pub fn standoff_r(&self) -> f64 {
        if self.name == SF32.name {
            return self.gauge_d * 0.5 + self.standoff * 7.5725_f64.to_radians().tan();
        }
        (self.gauge_d + self.standoff * 7.0 / 24.0) * 0.5
    }
}

/// SF32, owner's section (mm). Inside the spindle the 7.5725° half-angle
/// cone reaches about Z−42.9, with Ø20.6 relief near Z−10 to −18 and
/// a Ø18 drawbar stub to about Z−54 (overall 55.8). Those features are
/// above the gauge line and never add to stick-out or collision bands.
/// The exposed flange and bodies use the SK30 envelope.
pub const SF32: Taper = Taper { name: "SF32", gauge_d: 30.800, ..SK30 };

/// JIS B 6339 / MAS 403 BT30.
pub const BT30: Taper = Taper { name: "BT30", ring: "flange", gauge_d: 31.75, flange_d: 46.0, standoff: 2.0, flange_t: 20.0 };
/// JIS B 6339 / MAS 403 BT40.
pub const BT40: Taper = Taper { name: "BT40", ring: "flange", gauge_d: 44.45, flange_d: 63.0, standoff: 2.0, flange_t: 25.0 };
/// ASME B5.50 size 40 (CAT40, V-flange): 1.750 in gauge, 2.500 in
/// flange, 0.125 in standoff, 0.625 in flange.
pub const CAT40: Taper = Taper { name: "CAT40", ring: "flange", gauge_d: 44.45, flange_d: 63.5, standoff: 3.175, flange_t: 15.875 };

/// One ER collet size (ISO 15488) with its clamping nut (DIN 6499,
/// the standard round nut, not a slim "mini" nut).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ErSize {
    pub name: &'static str,
    /// The smallest and largest shank its collets clamp.
    pub min_bore: f64,
    pub max_bore: f64,
    /// How far (mm) below its nominal one collet still clamps (#4274, #6939).
    pub collapse: f64,
    /// The nut's outside diameter and length along the axis.
    pub nut_d: f64,
    pub nut_len: f64,
}

/// ER11: Ø0.5-7 collets, M14×0.75 nut; the round nut is drawn at the
/// top of its makers' Ø19-22 range.
pub const ER11: ErSize = ErSize { name: "ER11", min_bore: 0.5, max_bore: 7.0, collapse: 0.5, nut_d: 22.0, nut_len: 11.5 };
pub const ER16: ErSize = ErSize { name: "ER16", min_bore: 0.5, max_bore: 10.0, collapse: 1.0, nut_d: 32.0, nut_len: 17.5 };
pub const ER20: ErSize = ErSize { name: "ER20", min_bore: 1.0, max_bore: 13.0, collapse: 1.0, nut_d: 35.0, nut_len: 19.5 };
pub const ER25: ErSize = ErSize { name: "ER25", min_bore: 1.0, max_bore: 16.0, collapse: 1.0, nut_d: 42.0, nut_len: 20.0 };
pub const ER32: ErSize = ErSize { name: "ER32", min_bore: 2.0, max_bore: 20.0, collapse: 1.0, nut_d: 50.0, nut_len: 22.5 };
/// ER40: Ø3-26 collets, M50×1.5 nut; Ø63 round nut at its longest
/// common length.
pub const ER40: ErSize = ErSize { name: "ER40", min_bore: 3.0, max_bore: 26.0, collapse: 1.0, nut_d: 63.0, nut_len: 29.0 };
/// ER50 (#3919): Ø5-34 collets, M64×2 nut; the Ø78 round nut drawn 40
/// long (its makers list 35-39).
pub const ER50: ErSize = ErSize { name: "ER50", min_bore: 5.0, max_bore: 34.0, collapse: 1.0, nut_d: 78.0, nut_len: 40.0 };

/// The one ER table every chuck in the library draws from - the
/// taper-mounted ones and the standalone ones alike.
pub const ER_SIZES: [ErSize; 7] = [ER11, ER16, ER20, ER25, ER32, ER40, ER50];

/// The radius (mm) a Weldon body is drawn wider than its catalog
/// diameter: the side-lock clamp screw's head can stand proud of the
/// body (a worn or substitute screw, a shallow counterbore).
pub const WELDON_SCREW: f64 = 1.0;
/// The slope of the envelope drawn over the body-to-flange flare: it
/// rises one radial mm per axial mm (45 degrees), from the body's
/// radius to the flange's, ending at the flange's front face.
pub const FLARE: f64 = 1.0;

/// How the holder grips the tool.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Clamp {
    /// An ER collet chuck: the nut on the nose, a body as wide as the
    /// nut up to the flange.
    Er(ErSize),
    /// Integral keyless jaws with a continuous round-shank range (mm).
    DrillChuck { min_shank: f64, max_shank: f64, nose_d: f64, body_d: f64 },
    /// A Weldon side-lock holder: a plain body of `body_d` around a
    /// `bore` for the tool's shank.
    Weldon { bore: f64, body_d: f64 },
    /// A shrink-fit chuck (#3919): a `bore` for the tool's shank, a nose
    /// of `nose_d` that widens at the 4.5-degree outer taper to a body of
    /// `body_d` (the DIN 69882-8 table's d2 and d3), each drawn
    /// [`SHRINK_MARGIN`] wider in radius.
    Shrink { bore: f64, nose_d: f64, body_d: f64 },
    /// A hydraulic expansion chuck (#3919): a `bore` for the tool's
    /// shank, a tool-side diameter `nose_d` (d2) and an external body
    /// diameter `body_d` (the maker's D). It is drawn as one straight
    /// body of `body_d` plus [`HYDRAULIC_MARGIN`] from the nose face, so
    /// it is never smaller than the steel (`holder_library_hydraulic.rs`).
    Hydraulic { bore: f64, nose_d: f64, body_d: f64 },
}

/// One library entry: a taper (`None`: a standalone straight-shank
/// chuck), a clamp, a default gauge length (from the gauge line to the
/// holder's nose face).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HolderEntry {
    pub taper: Option<Taper>,
    pub clamp: Clamp,
    pub gauge_len: f64,
    /// The bore as the entry's name states it ("6 mm", "1/2 in").
    label: &'static str,
}

/// The nut, flange and body must leave at least this much (mm) of body
/// between them: a gauge length that does not is refused.
pub const MIN_BODY: f64 = 1.0;
/// The longest gauge length the library draws (mm).
pub const MAX_GAUGE: f64 = 500.0;
/// A Weldon bore takes a shank of its own size, within this (mm).
pub const BORE_SLACK: f64 = 0.02;

impl HolderEntry {
    /// The name the editor lists and MCP takes: "BT30 ER20",
    /// "BT40 Weldon 12 mm", "CAT40 Weldon 1/2 in", "ER20 chuck",
    /// "BT40 Shrink 12 mm".
    #[must_use]
    pub fn name(&self) -> String {
        match (self.taper, self.clamp) {
            (t, Clamp::DrillChuck { min_shank, max_shank, .. }) => {
                let mount = t.map_or(String::new(), |t| format!("{} ", t.name));
                format!("{mount}{DRILL_CHUCK} {min_shank}-{max_shank} mm")
            }
            (Some(t), Clamp::Er(er)) => format!("{} {}", t.name, er.name),
            (Some(t), Clamp::Weldon { .. }) => format!("{} Weldon {}", t.name, self.label),
            (Some(t), Clamp::Shrink { .. }) => format!("{} Shrink {}", t.name, self.label),
            (Some(t), Clamp::Hydraulic { .. }) => format!("{} Hydraulic {}", t.name, self.label),
            (None, Clamp::Er(er)) => format!("{} chuck", er.name),
            (None, Clamp::Weldon { .. }) => format!("Weldon {}", self.label),
            (None, Clamp::Shrink { .. }) => format!("Shrink {}", self.label),
            (None, Clamp::Hydraulic { .. }) => format!("Hydraulic {}", self.label),
        }
    }

    /// The radius the body is drawn at: the nut's, the Weldon body's
    /// plus [`WELDON_SCREW`], or the shrink-fit body's plus
    /// [`SHRINK_MARGIN`].
    #[must_use]
    pub fn body_r(&self) -> f64 {
        match self.clamp {
            Clamp::DrillChuck { body_d, .. } => body_d * 0.5,
            Clamp::Er(er) => er.nut_d * 0.5,
            Clamp::Weldon { body_d, .. } => body_d * 0.5 + WELDON_SCREW,
            Clamp::Shrink { body_d, .. } => body_d * 0.5 + SHRINK_MARGIN,
            Clamp::Hydraulic { body_d, .. } => body_d * 0.5 + HYDRAULIC_MARGIN,
        }
    }

    /// How far (mm, along the axis) below the flange's front face the
    /// flare envelope starts: the radial rise from body to flange over
    /// the [`FLARE`] slope (0 without a flange, or a body as wide).
    #[must_use]
    pub fn flare_len(&self) -> f64 {
        self.taper.map_or(0.0, |t| (t.flange_d * 0.5 - self.body_r()).max(0.0) / FLARE)
    }

    /// The shortest gauge length that still holds the flange, the nose
    /// (nut or body), and between them the flare or [`MIN_BODY`] of
    /// body, whichever is longer. A shrink-fit chuck's nose cone and
    /// flare share one envelope (`holder_library_shrink.rs`), so it needs only the
    /// flange and [`MIN_BODY`].
    #[must_use]
    pub fn min_gauge(&self) -> f64 {
        let front = self.taper.map_or(0.0, |t| t.front_face());
        match self.clamp {
            Clamp::DrillChuck { .. } => front + chuck::NOSE + MIN_BODY + chuck::BACK.max(self.flare_len()),
            Clamp::Er(er) => front + er.nut_len + MIN_BODY.max(self.flare_len()),
            Clamp::Weldon { .. } => front + MIN_BODY.max(self.flare_len()),
            Clamp::Shrink { .. } | Clamp::Hydraulic { .. } => front + MIN_BODY,
        }
    }

    /// Can the holder take a shank of `shank_d`? An ER chuck takes its
    /// collet range, a Weldon bore its own size.
    pub fn fits_shank(&self, shank_d: f64) -> Result<(), LibraryError> {
        let (ok, takes) = match self.clamp {
            Clamp::DrillChuck { min_shank, max_shank, .. } => (
                crate::connection_code::ConnectionCode::jaw_fit(min_shank, max_shank, shank_d),
                format!("a round shank Ø{min_shank}-{max_shank} mm"),
            ),
            Clamp::Er(er) => (
                shank_d >= er.min_bore - 1e-9 && shank_d <= er.max_bore + 1e-9,
                format!("{} collets, Ø{}-{} mm", er.name, er.min_bore, er.max_bore),
            ),
            Clamp::Weldon { bore, .. } | Clamp::Shrink { bore, .. } | Clamp::Hydraulic { bore, .. } => {
                ((shank_d - bore).abs() <= BORE_SLACK, format!("a Ø{bore:.3} mm shank"))
            }
        };
        if ok && shank_d.is_finite() { Ok(()) } else { Err(LibraryError::Shank { shank_d, takes }) }
    }

    /// The holder's half-outline (tip-up, as the spun profile reads it)
    /// with its nose face `nose` above the tool tip and the gauge line
    /// `gauge_len` above the nose: nose (nut or body), body up to the
    /// flare, the 45-degree flare envelope out to the flange's front
    /// face, the flange, the standoff, closed to the axis at the gauge
    /// line. A standalone chuck is its nut and body up to the gauge
    /// line.
    pub fn points(&self, nose: f64, gauge_len: f64) -> Result<Vec<SpunPoint>, LibraryError> {
        if !(nose.is_finite() && gauge_len.is_finite()) {
            return Err(LibraryError::NonFinite);
        }
        if nose < 0.0 {
            return Err(LibraryError::BelowTip);
        }
        let min = self.min_gauge();
        if gauge_len < min - 1e-9 {
            return Err(LibraryError::TooShort { min });
        }
        if gauge_len > MAX_GAUGE {
            return Err(LibraryError::TooLong);
        }
        let gauge = nose + gauge_len;
        let p = SpunPoint::line;
        let r = self.body_r();
        // The flange's front face and radius; a standalone chuck runs
        // its body up to the gauge line.
        let (front, fr) = self.taper.map_or((gauge, 0.0), |t| (gauge - t.front_face(), t.flange_d * 0.5));
        let mut pts = match self.clamp {
            Clamp::DrillChuck { nose_d, max_shank, .. } => chuck::envelope(nose, nose_d * 0.5, r, front, fr, max_shank),
            Clamp::Shrink { nose_d, .. } => shrink::envelope(nose, nose_d * 0.5 + SHRINK_MARGIN, r, front, fr),
            // One straight body from the nose face: the shrink envelope
            // with its nose already as wide as its body.
            Clamp::Hydraulic { .. } => shrink::envelope(nose, r, r, front, fr),
            Clamp::Er(_) | Clamp::Weldon { .. } => {
                let mut v = vec![p(nose, 0.0), p(nose, r)];
                if let Clamp::Er(er) = self.clamp {
                    // The nut, then the body as wide as the nut: the nut's
                    // top stays a point of its own so it can be edited.
                    v.push(p(nose + er.nut_len, r));
                }
                match self.taper {
                    None => v.extend([p(gauge, r), p(gauge, 0.0)]),
                    Some(_) => v.extend([p(front - self.flare_len(), r), p(front, fr.max(r)), p(front, fr)]),
                }
                v
            }
        };
        if let Some(t) = self.taper {
            let back = gauge - t.standoff;
            pts.push(p(back, fr));
            // A collar (no standoff) tops out at the gauge line.
            if t.standoff > 0.0 {
                pts.extend([p(back, t.standoff_r()), p(gauge, t.standoff_r())]);
            }
            pts.push(p(gauge, 0.0));
        }
        // A body as wide as the flange leaves a zero-length step.
        pts.dedup_by(|b, a| (a.z - b.z).hypot(a.r - b.r) < 1e-9);
        Ok(pts)
    }
}

#[path = "holder_library_entries.rs"]
mod entries;
pub use entries::library;

#[path = "holder_library_chuck.rs"]
mod chuck;
pub use chuck::{DRILL_CHUCK, DRILL_CHUCK_SIZES, DrillChuckSize};

/// One taper's entries (#3919): each ER size at its default gauge
/// length, then each Weldon bore at `weldon_gauge`.
fn family<'a>(taper: Taper, ers: &[(ErSize, f64)], bores: impl Iterator<Item = &'a Bore>, weldon_gauge: f64) -> Vec<HolderEntry> {
    let er = ers.iter().map(|&(e, gauge_len)| HolderEntry { taper: Some(taper), clamp: Clamp::Er(e), gauge_len, label: "" });
    let weldon = bores.map(|b| HolderEntry { taper: Some(taper), clamp: Clamp::Weldon { bore: b.1, body_d: b.2 }, gauge_len: weldon_gauge, label: b.0 });
    er.chain(weldon).collect()
}

/// The library entry called `name` (as [`HolderEntry::name`] states it,
/// case and spacing ignored).
pub fn find(name: &str) -> Result<HolderEntry, LibraryError> {
    let key = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ").to_ascii_lowercase();
    // Every fit and live review re-resolves the reference. The shipped
    // table is immutable, including its canonical entry names.
    static INDEX: std::sync::OnceLock<std::collections::HashMap<String, HolderEntry>> = std::sync::OnceLock::new();
    INDEX.get_or_init(|| library().into_iter().map(|e| (key(&e.name()), e)).collect())
        .get(&key(name)).copied().ok_or_else(|| LibraryError::Unknown(name.to_owned()))
}

#[path = "holder_library_tts.rs"]
mod tts;
pub use tts::{TTS, TTS_BODY_D};

#[path = "holder_library_din.rs"]
mod din;
pub use din::{ISO30, SK30, SK40, SK50};

#[path = "holder_library_hsk.rs"]
mod hsk;
pub use hsk::{HSK_A100, HSK_A125, HSK_A40, HSK_A50, HSK_A63, HSK_A80, HSK_E25, HSK_E32, HSK_E40, HSK_F63};

#[path = "holder_library_fifty.rs"]
mod fifty;
pub use fifty::{BT50, CAT50};

#[path = "holder_library_cat30.rs"]
mod cat30;
pub use cat30::CAT30;

#[path = "holder_library_shrink.rs"]
mod shrink;
pub use shrink::{SHRINK_MARGIN, SHRINK_TAPER};

#[path = "holder_library_error.rs"]
mod error;
pub use error::LibraryError;

#[path = "holder_library_hydraulic.rs"]
mod hydraulic;
pub use hydraulic::HYDRAULIC_MARGIN;

#[path = "holder_library_weldon.rs"]
mod weldon;
pub use weldon::{hydraulic_for, hydraulic_name, picker_rows, resolve, shrink_for, shrink_name, weldon_for, weldon_name, PickerRow};
use weldon::{Bore, INCH_BORES, METRIC_BORES};

#[path = "holder_library_ref.rs"]
mod reference;
pub use reference::HolderRef;

#[path = "holder_library_shape.rs"]
mod shape;
pub use shape::{tapers, HolderShape, ShapeClamp, ShapeError};

#[cfg(test)]
#[path = "holder_library_tests.rs"]
mod tests;
