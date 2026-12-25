//! How far above its tip a ball cutter's body stands at least the ball's
//! radius wide: the `reach` the finish envelope hands an upright ball's
//! scan (`stock_sim::envelope_scan_upright`), so a hidden top under the
//! part's own roof within it reads as beyond the ball's reach, not as
//! the pass's rest. Provenance: our own reading of the tool's atoms
//! (`probe::Cutter::atoms`); no vendor material.

use super::probe::{Cutter, Prof};

/// The length above the tip over which the body of `c` is at least `r`
/// wide without a break: the flutes, then each shank band and the holder
/// (or the modelled body) for as long as each stands that wide. `None`
/// for a cutter this law does not speak for - not a ball of radius `r`,
/// a pointed tip, an undercut head or a pilot - so the envelope keeps
/// every hidden top as rest there.
pub(super) fn reach(c: &Cutter, r: f64) -> Option<f64> {
    let ball = r.is_finite() && r > 0.0 && (c.radius - r).abs() <= 1e-9 * r.max(1.0) && c.corner_r >= c.radius;
    if !ball || c.tip_angle != 0.0 || c.undercut.is_some() || c.pilot.is_some() {
        return None;
    }
    let mut atoms = c.atoms();
    atoms.sort_by(|a, b| a.z0.total_cmp(&b.z0));
    // The ball's equator: from there up, a body no narrower than `r`
    // covers the column a touching ball stands over (`scan_reach`).
    let wide = r * (1.0 - 1e-9);
    let mut top = r;
    for a in &atoms {
        if a.z0 > top + 1e-9 {
            break; // a gap in the body: nothing above it counts
        }
        if matches!(a.prof, Prof::Flat(br) if br >= wide) {
            top = top.max(a.z1);
        } else if a.z1 > top {
            break; // a narrower band (a neck) stands above the reach so far
        }
    }
    (top > r).then_some(top)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::ToolGeom;
    use crate::verify::body_bands::NeckBands;
    use camcraft_tools::holder_profile::{HolderBand, HolderStack};
    use camcraft_tools::undercut::{Head, Undercut};

    fn ball(shank_radius: f64) -> Cutter {
        Cutter {
            radius: 3.0,
            corner_r: 3.0,
            tip_angle: 0.0,
            flute_len: 12.0,
            shank_radius,
            shank_len: 30.0,
            holder_radius: 20.0,
            holder_len: 40.0,
            body: None,
            neck: None,
            undercut: None,
            pilot: None,
            outline: None,
        }
    }

    #[test]
    fn a_ball_on_a_full_shank_reaches_through_its_holder() {
        assert_eq!(reach(&ball(3.0), 3.0), Some(82.0));
    }

    #[test]
    fn a_narrow_shank_ends_the_reach_at_the_flutes() {
        assert_eq!(reach(&ball(2.0), 3.0), Some(12.0));
    }

    #[test]
    fn a_flat_or_bull_nose_is_not_read() {
        let mut bull = ball(3.0);
        bull.corner_r = 1.0;
        assert_eq!(reach(&bull, 3.0), None);
        assert_eq!(reach(&ball(3.0), 2.5), None, "another ball's radius");
    }

    #[test]
    fn a_pointed_undercut_or_piloted_cutter_is_not_read() {
        let pointed = Cutter { tip_angle: 118.0, ..ball(3.0) };
        assert_eq!(reach(&pointed, 3.0), None, "a pointed tip");
        let head = Undercut { r: 3.0, height: 12.0, neck_r: 1.5, head: Head::Ball };
        let lollipop = Cutter { undercut: Some(head), ..ball(3.0) };
        assert_eq!(reach(&lollipop, 3.0), None, "an undercut head");
        let piloted = Cutter { pilot: Some((1.0, 4.0)), ..ball(3.0) };
        assert_eq!(reach(&piloted, 3.0), None, "a pilot");
    }

    #[test]
    fn a_drawn_neck_ends_the_reach_at_the_flutes() {
        // A full shank, necked to 2 mm radius for 10 mm over the flutes:
        // the wide shank above the neck does not count.
        let g = ToolGeom {
            radius: 3.0,
            nose_radius: 0.0,
            flute_len: 12.0,
            shank_radius: 3.0,
            shank_len: 30.0,
            holder_radius: 20.0,
            holder_len: 40.0,
        };
        let neck = vec![
            HolderBand { above: 12.0, len: 10.0, r: 2.0 },
            HolderBand { above: 22.0, len: 20.0, r: 3.0 },
        ];
        let stack = HolderStack { neck, ..HolderStack::cylinder(&g) };
        let necked = Cutter { neck: NeckBands::of(&g, &stack), ..ball(3.0) };
        assert!(necked.neck.is_some(), "the neck rides with the cutter");
        assert_eq!(reach(&necked, 3.0), Some(12.0));
    }
}
