//! The turning chain's own geometry (#1973, #3084): the axis directions
//! the machine file states or the RS-274 letters imply, the nested
//! work-turning pair among the rotaries, and where their lines meet -
//! the reading `turning_chain` builds the chain from and the first
//! traverse's sphere stands on. Split out of `turning_chain` under the
//! 400-line law (#7971 review); `meeting_point` is re-exported at its
//! path of old there.
//! Provenance: rigid motion about fixed lines (Craig, "Introduction to
//! Robotics"); RS-274 / ISO 841 rotary addresses; our own `.mch`
//! grammar. No vendor source.

use camcraft_geometry::geometry::Point3;

use crate::machine::AxisLimits;

pub(super) fn unit(d: [f64; 3]) -> Option<[f64; 3]> {
    let n = d[0].hypot(d[1]).hypot(d[2]);
    (n.is_finite() && n > 0.0).then(|| [d[0] / n, d[1] / n, d[2] / n])
}

/// The rotary's direction: its stated vector, else its RS-274 letter's
/// (A about X, B about Y, C about Z).
pub(super) fn dir_of(a: &AxisLimits) -> Option<[f64; 3]> {
    if let Some(d) = a.axis {
        return unit(d);
    }
    match a.name.trim().to_ascii_uppercase().as_str() {
        "A" => Some([1.0, 0.0, 0.0]),
        "B" => Some([0.0, 1.0, 0.0]),
        "C" => Some([0.0, 0.0, 1.0]),
        _ => None,
    }
}

/// The nested pair (parent, child) among `axes`' work-turning rotaries:
/// Ok(None) when none nest, Err when more than two rotaries turn the
/// work and some nest (a chain this reading does not judge).
pub(super) fn nested<'a>(axes: impl IntoIterator<Item = &'a AxisLimits>) -> Result<Option<(&'a AxisLimits, &'a AxisLimits)>, ()> {
    let turning: Vec<&AxisLimits> = axes.into_iter().filter(|a| a.rotary && a.turns_part == Some(true)).collect();
    let pairs: Vec<(&AxisLimits, &AxisLimits)> = turning
        .iter()
        .filter_map(|c| {
            let p = c.parent.as_deref()?;
            turning.iter().find(|a| a.name == p).map(|a| (*a, *c))
        })
        .collect();
    match pairs.as_slice() {
        [] => Ok(None),
        [(r, c)] if turning.len() == 2 => Ok(Some((*r, *c))),
        _ => Err(()),
    }
}

/// Where the lines of the nested work-turning rotaries among `axes` meet,
/// in the world frame of a setup whose WCS origin is `wcs` - the one
/// point every turn of the chain keeps its distance from (the first
/// traverse's sphere, #3084). None when no two rotaries nest or the child
/// states no offset: the first traverse's own law (#3084, #3127) keeps
/// those, as before. Err (why) when a line is unknown or the lines miss.
#[must_use]
pub fn meeting_point(axes: &[AxisLimits], wcs: [f64; 3]) -> Option<Result<Point3, String>> {
    let (root, child) = nested(axes).ok().flatten()?;
    let o = child.offset?;
    let (Some(u), Some(k)) = (dir_of(root), dir_of(child)) else {
        return Some(Err(format!("{} or {} states no axis line", root.name, child.name)));
    };
    // The A line through wcs - o along u meets the C line through wcs
    // along k where the offset has no part across both (u x k).
    let n = [u[1] * k[2] - u[2] * k[1], u[2] * k[0] - u[0] * k[2], u[0] * k[1] - u[1] * k[0]];
    let nn = n[0].hypot(n[1]).hypot(n[2]);
    let miss = if nn > 1e-12 { (o[0] * n[0] + o[1] * n[1] + o[2] * n[2]).abs() / nn } else { f64::INFINITY };
    if !(miss.is_finite() && miss <= 1e-6) {
        return Some(Err(format!("the {} and {} lines do not meet", root.name, child.name)));
    }
    // The point of the C line wcs + t k on the A line: (t k + o) x u = 0.
    let (ku, ou) = (k[0] * u[0] + k[1] * u[1] + k[2] * u[2], o[0] * u[0] + o[1] * u[1] + o[2] * u[2]);
    let t = (ou * ku - (o[0] * k[0] + o[1] * k[1] + o[2] * k[2])) / (1.0 - ku * ku);
    let x = Point3::new(wcs[0] + t * k[0], wcs[1] + t * k[1], wcs[2] + t * k[2]);
    Some(if x.is_finite() { Ok(x) } else { Err("the lines meet nowhere that can be stated".into()) })
}
