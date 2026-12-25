//! One walk of a toolpath over the stock grid: the entries (L5) and the
//! engagement of each planar feed against the stock that is left (L6).
//! Provenance: the radial engagement angle (the contact angle of the
//! cutter rim with the uncut stock, Altintas, "Manufacturing Automation",
//! 2000, ch. 2), read on a pixel stock model as in Choy and Chan
//! (Computer-Aided Design 35, 2003), with the rim meter of
//! `common/mask_grid.rs` (`contact_width`); our own design record (#4024).

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::geo2d::Point2;

use super::entries::{Entry, Open, descends};
use super::stock::{Stock, Z_EPS, points};
use super::{Reading, Spec};

/// One rim sample of the meter (72 samples over 180 degrees).
const RIM_STEP_DEG: f64 = 2.5;
/// A full-width cut reads all the samples of the forward half.
const FULL_DEG: f64 = 180.0 - 0.5 * RIM_STEP_DEG;
/// The stated tolerance of the limit compare, in degrees (#4606): an angle
/// within it of the cap is at the cap, not over it.
pub const LIMIT_TOL_DEG: f64 = 1e-6;

pub(super) struct Walk {
    pub entries: Vec<Entry>,
    pub over: Reading,
    pub worst_deg: f64,
    pub full_width: Reading,
}

/// The engagement angle in degrees from the radial depth that the rim
/// meter gives (`ae = r (1 - cos theta)`). The meter counts whole rim
/// samples, so theta is a whole number of steps. The round trip through
/// `cos` and `acos` adds a few ulps, and their sign differs between libm
/// builds (macOS ARM64 against Linux x86_64, #4606). The angle snaps to
/// the step, so that it is the same on each platform.
pub fn angle(ae: f64, r: f64) -> f64 {
    snap(raw_angle(ae, r))
}

/// The angle of the round trip, before the snap. The worst angle of the
/// readings stays on it, so that its pinned values do not move.
fn raw_angle(ae: f64, r: f64) -> f64 {
    (1.0 - ae / r).clamp(-1.0, 1.0).acos().to_degrees()
}

fn snap(deg: f64) -> f64 {
    (deg / RIM_STEP_DEG).round() * RIM_STEP_DEG
}

/// True when a feed at `deg` is above the limit: more than one rim step
/// above `limit_deg`, by more than `LIMIT_TOL_DEG` (#4606).
pub fn is_over(deg: f64, limit_deg: f64) -> bool {
    deg > limit_deg + RIM_STEP_DEG + LIMIT_TOL_DEG
}

/// True when a feed whose raw (unsnapped) worst angle is `raw_deg` is above
/// the limit. The walk decides on the snapped angle, not on the raw one
/// (#4606), so that a raw angle a few ulps from a step reads the same on
/// each platform.
pub fn is_over_raw(raw_deg: f64, limit_deg: f64) -> bool {
    is_over(snap(raw_deg), limit_deg)
}

pub(super) fn walk(path: &Toolpath, spec: &Spec, stock: &mut Stock) -> Walk {
    let mut out = Walk {
        entries: Vec::new(),
        over: Reading::default(),
        worst_deg: 0.0,
        full_width: Reading::default(),
    };
    let step = stock.grid.cell;
    let mut open: Option<Open> = None;
    for (i, m) in path.moves.iter().enumerate() {
        if descends(m, spec.top) {
            open = Some(Open::read(open.take(), i, m, stock));
        } else if let Some(o) = open.take() {
            out.entries.push(o.close(stock, spec.tool_r));
        }
        if m.from.z.min(m.to.z) >= spec.top {
            continue;
        }
        let cuts = m.kind != MoveKind::Rapid
            && (m.from.z - m.to.z).abs() < 1e-9
            && m.to.z < spec.top - Z_EPS;
        if !cuts && m.arc.is_none() {
            stock.sweep(m.from, m.to);
            continue;
        }
        let pts = points(m, step);
        let mut worst: Option<(f64, Point2)> = None;
        for w in pts.windows(2) {
            let [a, b] = [w[0], w[1]];
            stock.sweep(a, b);
            if !cuts {
                continue;
            }
            let at = Point2::new(b.x, b.y);
            let ae = stock.grid.contact_width(
                at,
                (b.x - a.x, b.y - a.y),
                b.z,
                stock.r,
                &stock.cuttable,
                &stock.top,
            );
            let deg = raw_angle(ae, stock.r);
            if worst.is_none_or(|(d, _)| deg > d) {
                worst = Some((deg, at));
            }
        }
        if let Some((deg, at)) = worst {
            out.worst_deg = out.worst_deg.max(deg);
            if is_over_raw(deg, spec.limit_deg) {
                out.over.add(at);
            }
            if snap(deg) >= FULL_DEG {
                out.full_width.add(at);
            }
        }
    }
    if let Some(o) = open.take() {
        out.entries.push(o.close(stock, spec.tool_r));
    }
    out
}
