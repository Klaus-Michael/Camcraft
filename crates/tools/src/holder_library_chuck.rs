//! Integral CNC keyless chucks. Closed envelopes from the public tables in docs/decisions/8734-keyless-drill-chucks-and-sf32.md (pointer: assets/tools/SOURCES.md).

use super::{
    BT30, BT40, BT50, CAT30, CAT40, CAT50, Clamp, HolderEntry, HolderShape, ISO30, SK30, SK40,
    SK50, ShapeClamp, SpunPoint, Taper,
};

pub const DRILL_CHUCK: &str = "Keyless drill chuck";
pub(super) const NOSE: f64 = 8.0;
pub(super) const BACK: f64 = 6.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrillChuckSize {
    pub min_shank: f64,
    pub max_shank: f64,
    pub nose_d: f64,
    pub gauge_len: f64,
}

pub const DRILL_CHUCK_SIZES: [DrillChuckSize; 3] = [
    DrillChuckSize {
        min_shank: 0.3,
        max_shank: 8.0,
        nose_d: 38.0,
        gauge_len: 111.0,
    },
    DrillChuckSize {
        min_shank: 1.0,
        max_shank: 13.0,
        nose_d: 50.0,
        gauge_len: 132.0,
    },
    DrillChuckSize {
        min_shank: 1.0,
        max_shank: 16.0,
        nose_d: 58.0,
        gauge_len: 130.0,
    },
];

impl DrillChuckSize {
    #[must_use]
    pub fn shape(self, taper: Taper) -> HolderShape {
        HolderShape {
            taper,
            clamp: ShapeClamp::DrillChuck {
                min_shank: self.min_shank,
                max_shank: self.max_shank,
            },
            bore: 0.0,
            gauge_len: self.gauge_len,
            nose_d: self.nose_d,
            largest_d: self.nose_d + 2.0,
        }
    }
}

impl HolderEntry {
    /// Radius for dimensioning the nose separately from the sleeve.
    #[must_use]
    pub fn nose_r(&self) -> f64 {
        match self.clamp {
            Clamp::DrillChuck { nose_d, .. } => nose_d * 0.5,
            _ => self.body_r(),
        }
    }
}

pub(super) fn entries() -> impl Iterator<Item = HolderEntry> {
    [
        BT30, BT40, BT50, CAT30, CAT40, CAT50, SK30, SK40, SK50, ISO30,
    ]
    .into_iter()
    .flat_map(|t| {
        DRILL_CHUCK_SIZES.map(|size| {
            let shape = size.shape(t);
            HolderEntry {
                taper: Some(t),
                clamp: Clamp::DrillChuck {
                    min_shank: size.min_shank,
                    max_shank: size.max_shank,
                    nose_d: shape.nose_d,
                    body_d: shape.largest_d,
                },
                gauge_len: shape.gauge_len,
                label: "",
            }
        })
    })
}

/// Full closed diameter even over the jaws. Step out to the flange
/// early. On small mounts the sleeve may itself overhang the flange.
pub(super) fn envelope(
    nose: f64,
    rn: f64,
    r: f64,
    front: f64,
    fr: f64,
    capacity: f64,
) -> Vec<SpunPoint> {
    let p = SpunPoint::line;
    let back = fr.max(r);
    let early = nose + if capacity <= 8.0 { 54.0 } else { 70.0 };
    let step = (front - BACK.max((fr - r) / super::FLARE)).min(early);
    vec![
        p(nose, 0.0),
        p(nose, rn),
        p(nose + NOSE, rn),
        p(nose + NOSE, r),
        p(step, r),
        p(step, back),
        p(front, back),
        p(front, fr),
    ]
}
