//! Radial picks on a native parting kerf, form valley or internal boring ride.
//! Provenance: our own generated tool sweeps and lathe clearance laws.

use crate::cl::{Move, MoveKind, Toolpath};
use crate::geometry::{Point3, Triangle};
use crate::machining2d::GenError;
use crate::path_picks::{PathPicks, PickRole};

use super::profile::Frame;
use super::start_exit::{Bar, EPS};

/// A parting blade and a crown gauge keep the axial footprint of their
/// native plunge. A boring bar keeps its centred axial approach and retract.
pub enum RadialCut {
    Part,
    Form,
    Bore,
}

impl RadialCut {
    fn label(&self) -> &'static str {
        match self {
            Self::Part => "Parting",
            Self::Form => "Form Turning",
            Self::Bore => "Boring",
        }
    }
}

/// Add radial plunge or withdrawal links, an axial transfer in exterior air,
/// or a point on the bore's centred route. The native cutting stations and
/// depths remain fixed. The document judges the resulting stock and fixture clearance.
pub fn with_radial_picks(
    mut path: Toolpath,
    facets: &[Triangle],
    stock: Option<&[Triangle]>,
    picks: &PathPicks,
    kind: RadialCut,
    width: f64,
    tolerance: f64,
) -> Result<Toolpath, GenError> {
    if picks.is_empty() {
        return Ok(path);
    }
    let frame = Frame::about(facets)?;
    let bar = match kind {
        RadialCut::Bore => None,
        _ => Some(Bar::grown(
            facets,
            stock,
            &frame,
            (tolerance, 0.5 * width),
            "the tolerance in radius or half the tool width axially",
        )?),
    };
    for role in [PickRole::Start, PickRole::Exit] {
        let Some(mut pick) = picks.first(role) else { continue };
        let refuse = |why: &str| GenError::Invalid(format!("{}: the {} point {why}", kind.label(), role.word()));
        let start = role == PickRole::Start;
        let mut moves = path.moves.iter();
        let i = if start {
            moves.position(|m| m.kind == MoveKind::Feed)
        } else {
            moves.rposition(|m| m.kind == MoveKind::Feed)
        }
        .ok_or_else(|| refuse("has no cutting pass"))?;
        let cut = path.moves[i];
        if cut.arc.is_some() {
            return Err(refuse("needs a linear connection to the cutting pass"));
        }
        let retract = path.moves.get(i + 1).copied();
        let link = if start {
            cut.from
        } else {
            retract
                .filter(|m| m.kind == MoveKind::Rapid)
                .ok_or_else(|| refuse("has no radial retract"))?
                .to
        };
        let (station, wall) = frame.sr(cut.to);
        let (link_station, link_r) = frame.sr(link);
        let z = pick.z.ok_or_else(|| refuse("needs a Z in the lathe plane"))?;
        // The two-coordinate Geometry rows store Y=0. Realize their X/Z
        // on the spindle's model-X meridian, including a translated spindle.
        let axis_at_z = frame.point(0.0, frame.station_of(z));
        if pick.xy.y == 0.0 {
            pick.xy.y = axis_at_z.y;
        }
        let point = Point3::new(pick.xy.x, pick.xy.y, z);
        let (s, r) = frame.sr(point);
        // sr() is unsigned. The approach side is +model X relative to the
        // fitted spindle, in the plane spanned by that spindle and model X.
        let from_axis = point - frame.point(0.0, s);
        let spindle = frame.point(0.0, 1.0) - frame.point(0.0, 0.0);
        let normal = spindle.cross(Point3::new(1.0, 0.0, 0.0));
        if !(s.is_finite()
            && r.is_finite()
            && from_axis.x >= -EPS
            && from_axis.dot(normal).abs() <= EPS * normal.dot(normal).sqrt())
        {
            return Err(refuse(
                "must be a finite point on the approach side of the lathe (Z, X) plane",
            ));
        }
        let off_station = (s - station).abs() > EPS;
        if (station - link_station).abs() > EPS || (bar.is_none() && wall <= link_r + EPS) {
            return Err(refuse(
                "needs a distinct native radial plunge or withdrawal at the cutting station",
            ));
        }
        let at = frame.point(r, s);
        if bar.is_none() && off_station {
            if (r - link_r).abs() > EPS {
                return Err(refuse(&format!(
                    "must align with the bore ride at station Z {} mm or use model X {} mm for the centred nose at this Z",
                    frame.height_of(station),
                    axis_at_z.x + link_r / normal.dot(normal).sqrt()
                )));
            }
            if !split_centred_rapid(&mut path, i, cut, at, start, &frame) {
                return Err(refuse("is outside the centred axial approach or retract"));
            }
            continue;
        }
        let radial = if off_station { frame.point(r, station) } else { at };
        if let Some(bar) = &bar {
            // The axial transfer is at the requested radius, wholly in air.
            // Only a radial feed at the native station enters the material:
            // the whole crown or blade keeps its original axial footprint.
            bar.in_air(&frame, pick, &format!("{} point", role.word()))
                .map_err(|why| GenError::Invalid(format!("{}: {why}", kind.label())))?;
            if r <= wall + EPS || bar.crossed((s, r), (station, r)) || bar.crossed((station, r), (link_station, link_r))
            {
                return Err(refuse(
                    "would take the full tool width through the stock or chuck on the link; move it radially outward",
                ));
            }
        } else if r < link_r - EPS || r >= wall - EPS {
            return Err(refuse(
                "must lie between the centred boring bar and the bore wall, clear of the wall",
            ));
        }
        if start {
            path.moves[i].from = radial;
            if off_station {
                path.moves.insert(
                    i,
                    Move {
                        from: at,
                        to: radial,
                        ..cut
                    },
                );
                path.moves.insert(
                    i,
                    Move {
                        kind: MoveKind::Rapid,
                        from: radial,
                        to: at,
                        feed: None,
                        ..cut
                    },
                );
            }
            if i == 0 || radial != cut.from {
                path.moves.insert(
                    i,
                    Move {
                        kind: MoveKind::Rapid,
                        from: cut.from,
                        to: radial,
                        feed: None,
                        ..cut
                    },
                );
            }
        } else {
            if radial == link {
                path.moves.remove(i + 1);
            } else {
                path.moves[i + 1].from = radial;
            }
            if off_station {
                path.moves.insert(
                    i + 1,
                    Move {
                        kind: MoveKind::Rapid,
                        from: at,
                        to: radial,
                        feed: None,
                        ..cut
                    },
                );
                path.moves.insert(
                    i + 1,
                    Move {
                        from: radial,
                        to: at,
                        ..cut
                    },
                );
            }
            path.moves.insert(
                i + 1,
                Move {
                    from: cut.to,
                    to: radial,
                    ..cut
                },
            );
        }
    }
    Ok(path)
}

/// Split the native centred rapid at a point on that very segment. Its
/// approach half after the pick, or withdrawal half up to it, runs at feed.
fn split_centred_rapid(
    path: &mut Toolpath,
    cut_index: usize,
    cut: Move,
    at: Point3,
    start: bool,
    frame: &Frame,
) -> bool {
    let index = if start {
        cut_index.checked_sub(1)
    } else {
        cut_index.checked_add(2)
    };
    let Some((index, axial)) = index.and_then(|j| path.moves.get(j).copied().map(|m| (j, m))) else {
        return false;
    };
    let (s, link_r) = frame.sr(at);
    let (s0, r0) = frame.sr(axial.from);
    let (s1, r1) = frame.sr(axial.to);
    if axial.kind != MoveKind::Rapid
        || (r0 - link_r).abs() > EPS
        || (r1 - link_r).abs() > EPS
        || s < s0.min(s1) - EPS
        || s > s0.max(s1) + EPS
    {
        return false;
    }
    // This feed follows a native rapid exactly. The document judges
    // its entire swept bar as a rapid, without crediting any removal.
    let rapid = if start {
        Move { to: at, ..axial }
    } else {
        Move { from: at, ..axial }
    };
    let air = if start {
        Move {
            from: at,
            to: axial.to,
            ..cut
        }
    } else {
        Move {
            from: axial.from,
            to: at,
            ..cut
        }
    };
    let split = if start { [rapid, air] } else { [air, rapid] };
    // Keep a zero-length positioning rapid at home: a post emits move ends.
    path.moves.splice(index..=index, split);
    true
}

// A translated spindle must not turn a far-side or lateral pick into a
// legal positive radius through Frame::sr's unsigned distance.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::cl::PathBuilder;
    use crate::geo2d::Point2;
    use crate::path_picks::PathPick;

    #[test]
    fn translated_spindle_reads_the_side_and_plane_of_the_stated_point() {
        let d = Point3::new(30.0, 5.0, 0.0);
        let shift = |p: Point3| Point3::new(p.x + d.x, p.y + d.y, p.z + d.z);
        let model: Vec<_> = crate::geometry::cylinder(12.0, 32.0, 32)
            .facets
            .iter()
            .map(|t| Triangle::new(shift(t.a), shift(t.b), shift(t.c)))
            .collect();
        let f = Frame::about(&model).unwrap();
        let at = |r, z| f.point(r, f.station_of(z));
        let mut b = PathBuilder::new(at(8.0, 35.0));
        b.push(MoveKind::Rapid, at(8.0, 10.0), None);
        b.push(MoveKind::Feed, at(2.0, 10.0), Some(60.0));
        b.push(MoveKind::Rapid, at(8.0, 10.0), None);
        b.push(MoveKind::Rapid, at(8.0, 35.0), None);
        let path = b.finish();
        for (x, y, safe) in [
            (40.0, 0.0, true),
            (40.0, 5.0, true),
            (20.0, 0.0, false),
            (40.0, 2.0, false),
        ] {
            let p = PathPick {
                xy: Point2::new(x, y),
                z: Some(10.0),
            };
            let picks = PathPicks {
                start: vec![p],
                exit: Vec::new(), tabs: Vec::new(),
            };
            let result = with_radial_picks(path.clone(), &model, None, &picks, RadialCut::Part, 3.0, 0.05);
            if safe {
                let got = result.unwrap();
                let cut = got.moves.iter().find(|m| m.kind == MoveKind::Feed).unwrap();
                assert!((f.sr(cut.from).1 - 10.0).abs() < 1e-8);
            } else {
                let why = result.unwrap_err().to_string();
                assert!(
                    why.contains("Parting: the start point") && why.contains("approach side"),
                    "{why}"
                );
            }
        }
    }
}
