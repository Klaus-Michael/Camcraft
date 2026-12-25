//! #4390: a user holder's outline as the holder form's outline editor
//! and its STEP import write it, and the law that keeps it "never smaller
//! than the steel". A free outline has no shape values, so the steel is
//! what the holder's kind states: the outline covers the holder from its
//! nose face (the workpiece-side port) up to the gauge line (the MCS,
//! z = 0), and over that span its radius is larger than the largest shank
//! the holder clamps (an ER collet's largest bore, a Weldon or a
//! shrink-fit bore). Each refusal names the value. The steel above the
//! gauge line (the taper, a pull stud) is not checked: a pull stud is
//! often narrower than a large bore.
//! Provenance: our own rule over our own component geometry and
//! connection codes (ISO 15488 ER sizes as recorded in
//! docs/decisions/792-er-collets.md); no HSMWorks material involved.

use super::{ComponentBody, ComponentGeometry, GeometryError};
use crate::component::ComponentKind;
use crate::connection_code::ConnectionCode;
use crate::holder_library::ER_SIZES;
use crate::spun::SpunPoint;

/// The slack (mm) of the span ends: float dust, far below a drawn step.
const TOL: f64 = 1e-6;

/// Why a holder outline is refused. Each refusal names the value.
#[derive(Clone, Debug, PartialEq)]
pub enum OutlineError {
    /// The holder states no port of this name to measure the nose from.
    NoPort(String),
    /// The points are no outline (the spun-profile law names the point).
    Body(GeometryError),
    /// The outline's lowest height is `gap` mm above the nose face.
    StartsAboveNose { gap: f64 },
    /// The outline's top is `gap` mm below the gauge line.
    EndsBelowGauge { gap: f64 },
    /// At `above_nose` mm above the nose face the outline has radius `r`,
    /// inside the Ø`bore_d` bore the holder clamps.
    InsideBore { above_nose: f64, r: f64, bore_d: f64 },
}

impl core::fmt::Display for OutlineError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::NoPort(p) => write!(f, "the holder has no port '{p}' to measure its nose face from"),
            Self::Body(e) => write!(f, "{e}"),
            Self::StartsAboveNose { gap } => {
                write!(f, "the outline starts {gap:.3} mm above the nose face - it must cover the holder from its nose")
            }
            Self::EndsBelowGauge { gap } => {
                write!(f, "the outline ends {gap:.3} mm below the gauge line - it must cover the holder up to the gauge line")
            }
            Self::InsideBore { above_nose, r, bore_d } => write!(
                f,
                "the outline at {above_nose:.3} mm above the nose face has a radius of {r:.3} mm, inside the Ø{bore_d} mm bore it clamps"
            ),
        }
    }
}

impl std::error::Error for OutlineError {}

/// The largest shank diameter (mm) a holder of `kind` clamps, when its
/// workpiece side states one: an ER collet's largest bore, a Weldon or a
/// shrink-fit bore. `None` for any other component.
#[must_use]
pub fn clamped_d(kind: &ComponentKind) -> Option<f64> {
    let ComponentKind::AdaptiveItem { csw, .. } = kind else {
        return None;
    };
    match csw {
        ConnectionCode::DrillChuck { max_shank, .. } => Some(*max_shank),
        ConnectionCode::Er { size } => {
            let name = format!("ER{size}");
            ER_SIZES.iter().find(|e| e.name == name).map(|e| e.max_bore)
        }
        ConnectionCode::Weldon { d } | ConnectionCode::Cylindrical { d } => Some(*d),
        _ => None,
    }
}

/// The value of the segment `a`-`b` (z rising) at height `z`.
fn r_at(a: (f64, f64), b: (f64, f64), z: f64) -> f64 {
    let t = ((z - a.0) / (b.0 - a.0)).clamp(0.0, 1.0);
    a.1 + t * (b.1 - a.1)
}

impl ComponentGeometry {
    /// The steel law of a holder of `kind` measured from port `port` (the
    /// nose face): see the module. It passes when the kind states no
    /// clamp, or the geometry has no body or no such port - it is a
    /// holder law only.
    ///
    /// Over the span from the nose face to the gauge line, each segment of
    /// the flattened outline (arcs included) is checked at its two ends,
    /// clipped to the span: between them the outline is straight, so its
    /// radius there lies between the two. A segment at one constant height
    /// (a radial face, such as the nose face itself) is skipped: the
    /// segments either side of it carry the radius at that height. A
    /// segment at one constant radius is checked like any other.
    pub fn holder_steel(&self, kind: &ComponentKind, port: &str) -> Result<(), OutlineError> {
        let (Some(bore_d), Some(frame), Some(body)) = (clamped_d(kind), self.port(port), self.body()) else {
            return Ok(());
        };
        let (nose, base) = (frame.origin()[2], body.base());
        let pts = body.profile().outline();
        let (Some(first), Some(last)) = (pts.first(), pts.last()) else {
            return Ok(());
        };
        if first.0 + base > nose + TOL {
            return Err(OutlineError::StartsAboveNose { gap: first.0 + base - nose });
        }
        if last.0 + base < -TOL {
            return Err(OutlineError::EndsBelowGauge { gap: -(last.0 + base) });
        }
        let (lo, hi) = (nose - base, -base);
        let bore_r = bore_d * 0.5;
        for w in pts.windows(2) {
            let (a, b) = (w[0], w[1]);
            if (b.0 - a.0).abs() <= 1e-9 {
                continue;
            }
            let (z0, z1) = (a.0.max(lo), b.0.min(hi));
            if z0 > z1 {
                continue;
            }
            for z in [z0, z1] {
                let r = r_at(a, b, z);
                if r <= bore_r {
                    return Err(OutlineError::InsideBore { above_nose: z - lo, r, bore_d });
                }
            }
        }
        Ok(())
    }

    /// The same holder with its body outline `points` (heights from the
    /// body's base, which stays where it is; a holder with no body has its
    /// base on the nose face). The ports, the bore stops and the cutting
    /// point stay. Refused by name: a port `port` the holder does not
    /// have, points that are no outline, and the steel law
    /// ([`Self::holder_steel`]).
    pub fn with_holder_outline(&self, kind: &ComponentKind, port: &str, points: Vec<SpunPoint>) -> Result<Self, OutlineError> {
        let nose = self.port(port).ok_or_else(|| OutlineError::NoPort(port.to_owned()))?.origin()[2];
        let base = self.body().map_or(nose, ComponentBody::base);
        let body = ComponentBody::new(points, base).map_err(OutlineError::Body)?;
        let out = Self { body: Some(body), ..self.clone() };
        out.holder_steel(kind, port)?;
        Ok(out)
    }
}

#[cfg(test)]
#[path = "component_geometry_outline_tests.rs"]
mod tests;
