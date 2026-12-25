//! Drilling cutting data (#897): the spindle speed and the feed per
//! revolution a twist drill, a spot drill and a center drill start from,
//! by work material, edge material and diameter.
//!
//! Provenance: the relations n = Vc*1000/(pi*D) and vf = f*n are the
//! textbook drilling relations (machine-tool handbook drilling chapters).
//! Every NUMBER below is our own conservative starting value, picked at or
//! under the middle of the ranges that public handbooks (Machinery's
//! Handbook-style drilling speed and feed tables for HSS and carbide
//! twist drills, feed per revolution rising with diameter from about
//! 0.01 mm at 1 mm to about 0.2 mm at 25 mm and 0.3 mm at 50 mm) print per material group.
//! No tool maker's table, catalog or data file was copied.
//!
//! Pure module: no flecs, no I/O.

use crate::cutting::{ToolMaterial, WorkMaterial};

/// One row: the cutting-speed window (m/min) for HSS and for carbide, and
/// the row's feed-per-rev multiplier against the steel reference curve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrillRow {
    pub material: WorkMaterial,
    pub hss: (f64, f64),
    pub carbide: (f64, f64),
    pub feed_scale: f64,
}

const fn row(material: WorkMaterial, hss: (f64, f64), carbide: (f64, f64), feed_scale: f64) -> DrillRow {
    DrillRow { material, hss, carbide, feed_scale }
}

/// The table, in `WorkMaterial::ALL` order (pinned by a test).
pub const DRILL_TABLE: [DrillRow; 13] = [
    row(WorkMaterial::Aluminium6061, (70.0, 110.0), (120.0, 200.0), 1.4),
    row(WorkMaterial::MildSteel, (20.0, 30.0), (60.0, 100.0), 1.0),
    row(WorkMaterial::Stainless304, (8.0, 14.0), (30.0, 50.0), 0.7),
    row(WorkMaterial::GreyCastIron, (18.0, 28.0), (60.0, 100.0), 1.0),
    row(WorkMaterial::Brass, (50.0, 80.0), (100.0, 160.0), 1.2),
    row(WorkMaterial::Plastics, (30.0, 60.0), (80.0, 140.0), 1.2),
    row(WorkMaterial::Softwood, (50.0, 100.0), (80.0, 150.0), 1.5),
    row(WorkMaterial::Hardwood, (40.0, 80.0), (70.0, 120.0), 1.2),
    row(WorkMaterial::Mdf, (50.0, 100.0), (80.0, 150.0), 1.4),
    row(WorkMaterial::Plywood, (40.0, 80.0), (70.0, 120.0), 1.3),
    row(WorkMaterial::Acrylic, (25.0, 50.0), (50.0, 90.0), 0.8),
    row(WorkMaterial::Hdpe, (40.0, 80.0), (70.0, 120.0), 1.2),
    row(WorkMaterial::Copper, (30.0, 50.0), (80.0, 140.0), 1.0),
];

/// The steel reference curve: feed per revolution (mm/rev) at a drill
/// diameter (mm). Between two anchors the feed is linear; under the first
/// anchor it falls linearly to zero, past the last it holds.
const FEED_CURVE: [(f64, f64); 8] =
    [(0.5, 0.005), (1.0, 0.012), (2.0, 0.025), (3.0, 0.04), (6.0, 0.07), (12.0, 0.12), (25.0, 0.20), (50.0, 0.28)];

/// The share of a drill's feed a carbide drill takes: a solid carbide
/// drill is stiffer but less forgiving of a heavy chip. Our own factor.
pub const CARBIDE_FEED_SHARE: f64 = 0.8;
/// The share of a drill's feed a spot drill takes: a short rigid point
/// cuts its dimple with both lips at once and a rubbing start. Our own
/// factor.
pub const SPOT_FEED_SHARE: f64 = 0.8;

/// The most feed per revolution that the drill table lets stand: our own
/// factor. The table states a start at or under the middle of the printed
/// range, and the top of such a range is about twice its middle.
pub const FEED_CEILING_SHARE: f64 = 2.0;

/// The row of work material `m`.
#[must_use]
pub fn drill_row(m: WorkMaterial) -> DrillRow {
    DRILL_TABLE[m as usize]
}

/// The cutting-speed window of `m` for edge material `tm`, m/min.
#[must_use]
pub fn vc_window(m: WorkMaterial, tm: ToolMaterial) -> (f64, f64) {
    let r = drill_row(m);
    match tm {
        ToolMaterial::Hss => r.hss,
        ToolMaterial::Carbide => r.carbide,
    }
}

/// The steel reference feed per revolution at diameter `d`, mm/rev.
/// `None` for a diameter that is not a finite positive number.
#[must_use]
pub fn reference_feed(d: f64) -> Option<f64> {
    if !(d.is_finite() && d > 0.0) {
        return None;
    }
    let (d0, f0) = FEED_CURVE[0];
    if d < d0 {
        return Some(f0 * d / d0);
    }
    let last = FEED_CURVE[FEED_CURVE.len() - 1];
    if d >= last.0 {
        return Some(last.1);
    }
    FEED_CURVE.windows(2).find(|w| d < w[1].0).map(|w| {
        let ((da, fa), (db, fb)) = (w[0], w[1]);
        fa + (fb - fa) * (d - da) / (db - da)
    })
}

/// Feed per revolution for a twist drill of diameter `d` in `m` with an
/// edge of `tm`, mm/rev. `None` for a diameter that makes no feed.
#[must_use]
pub fn feed_per_rev(m: WorkMaterial, tm: ToolMaterial, d: f64) -> Option<f64> {
    let base = reference_feed(d)? * drill_row(m).feed_scale;
    let f = match tm {
        ToolMaterial::Hss => base,
        ToolMaterial::Carbide => base * CARBIDE_FEED_SHARE,
    };
    f.is_finite().then_some(f)
}

#[cfg(test)]
#[path = "drill_data_tests.rs"]
mod tests;
