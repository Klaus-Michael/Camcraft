//! The all-air finish note (M13.8) and the all-air Face note (#7910): our own wiring of the sim crate's `verify::cuts_no_material` verdict onto a generated 3D finish or Face; no vendor material consulted.

use crate::cl::Toolpath;
use crate::geometry::Triangle;
use crate::tools::ToolGeom;
use crate::verify::{self, Mode};

use super::material::{GOUGE_TOL, Z_TOL};
use super::OpParams;

/// The note an all-air finish carries. The envelope laws speak only
/// where the swept ball meets the part, so a finish whose every cut
/// stands above all material verifies silent - and that silence must
/// not read as a finished surface. Not a warning: nothing unsafe
/// happens, so it does not hold the post; it says by name that the op
/// removes nothing.
pub const AIR_NOTE: &str = "finish cuts no material: every cutting move stands above all stock \
                            and part material - check the op's heights";

/// #7910: the note a Face carries when every cut stands at or above
/// all material. A Face at the stock top touches the stock and removes
/// nothing (a new Face with no part, or with a part as high as its
/// stock), so its zero-depth pass is noted, not passed as OK. The words
/// do not send the user to the part top: the plane can be there already. Advisory like [`AIR_NOTE`]: it
/// does not hold the post.
pub const FACE_AIR_NOTE: &str = "Face cuts no material: every cut stands at or above the stock top - \
                                 no stock stands over Cut Z. Raise the stock top or lower Cut Z";

/// The words every [`FACE_AIR_NOTE`] starts with. A saved project keeps
/// the notes of its cached path, so a reader asks for these words, not
/// for the whole note of today.
pub const FACE_AIR_LEAD: &str = "Face cuts no material:";

/// `path` with [`AIR_NOTE`] added when it is an Envelope (3D finish)
/// path that `verify::cuts_no_material` proves clean of all material:
/// the stock top and the part's highest vertex, plus the gouge
/// tolerance. #7910: a Face gets [`FACE_AIR_NOTE`] when every cut
/// stands at or above the stock top and the highest vertex of `solids`
/// (its source, then the setup's parts it keeps: a part over the stock
/// top is material), less the height tolerance. Any path it cannot prove is
/// returned untouched - its verdict stays with the laws that judged it.
pub(super) fn air_noted(
    mut path: Toolpath,
    (mode, params): (Mode, &OpParams),
    solids: [&[Triangle]; 3],
    stock_top_z: f64,
    geom: &ToolGeom,
) -> Toolpath {
    let [facets, ..] = solids;
    if mode == Mode::Envelope
        && verify::cuts_no_material(&path, Some(facets), stock_top_z, geom, GOUGE_TOL)
        && !path.notes.iter().any(|n| n == AIR_NOTE)
    {
        path.notes.push(AIR_NOTE.to_owned());
    }
    if matches!(params, OpParams::Face { .. }) && face_cuts_air(&path, solids, stock_top_z, geom) && !path.notes.iter().any(|n| n == FACE_AIR_NOTE) {
        path.notes.push(FACE_AIR_NOTE.to_owned());
    }
    path
}

/// Whether every cut of a Face stands at or above the material top (the
/// stock top and every vertex of `solids`) less [`Z_TOL`]: a cut AT the
/// top removes nothing. Same proof as [`AIR_NOTE`]'s (upright, planar
/// cuts only), on a floor that the cut may touch.
fn face_cuts_air(path: &Toolpath, solids: [&[Triangle]; 3], stock_top_z: f64, geom: &ToolGeom) -> bool {
    let top = solids.iter().flat_map(|s| s.iter()).flat_map(|t| [t.a.z, t.b.z, t.c.z]).fold(stock_top_z, f64::max);
    verify::cuts_no_material(path, None, top - Z_TOL, geom, 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cl::{Move, MoveKind};
    use crate::geometry::Point3;

    fn geom() -> ToolGeom {
        ToolGeom {
            radius: 3.0,
            nose_radius: 0.0,
            flute_len: 20.0,
            shank_radius: 3.0,
            shank_len: 30.0,
            holder_radius: 15.0,
            holder_len: 40.0,
        }
    }

    /// One part facet whose top vertex stands at Z 10.
    fn part() -> Vec<Triangle> {
        let p = Point3::new;
        vec![Triangle::new(p(0.0, 0.0, 0.0), p(10.0, 0.0, 0.0), p(0.0, 10.0, 10.0))]
    }

    fn finish() -> OpParams {
        super::super::seed_params(super::super::OpType::Finish3D.ordinal())
    }

    fn face() -> OpParams {
        super::super::seed_params(super::super::OpType::Face.ordinal())
    }

    fn pass(z: f64) -> Toolpath {
        let p = Point3::new;
        Toolpath::new(vec![
            Move::new(MoveKind::Rapid, p(0.0, 0.0, 30.0), p(0.0, 0.0, z), None),
            Move::new(MoveKind::Feed, p(0.0, 0.0, z), p(10.0, 0.0, z), Some(500.0)),
        ])
    }

    #[test]
    fn an_all_air_finish_carries_the_note_once_and_a_cutting_one_none() {
        let f = part();
        // Above the part top (10) and the stock top (12): noted, once
        // even when re-run on an already noted path.
        let t = air_noted(pass(15.0), (Mode::Envelope, &finish()), [&f, &[], &[]], 12.0, &geom());
        assert_eq!(t.notes, vec![AIR_NOTE.to_owned()]);
        let t = air_noted(t, (Mode::Envelope, &finish()), [&f, &[], &[]], 12.0, &geom());
        assert_eq!(t.notes.len(), 1);
        // Between the part top and the stock top: it may cut stock, so
        // no proof and no note.
        assert!(air_noted(pass(11.0), (Mode::Envelope, &finish()), [&f, &[], &[]], 12.0, &geom()).notes.is_empty());
        // Down at the part: it cuts.
        assert!(air_noted(pass(5.0), (Mode::Envelope, &finish()), [&f, &[], &[]], 12.0, &geom()).notes.is_empty());
        // Not a finish: the other kinds' air is their own laws' matter.
        assert!(air_noted(pass(15.0), (Mode::Boundary, &finish()), [&f, &[], &[]], 12.0, &geom()).notes.is_empty());
    }

    #[test]
    fn a_face_at_or_over_the_material_top_carries_its_note_once_and_a_cutting_one_none() {
        // The part (top 10) under stock with its top at 12.
        let f = part();
        let noted = |z: f64, keep: &[Triangle]| air_noted(pass(z), (Mode::Boundary, &face()), [&f, keep, &[]], 12.0, &geom()).notes;
        assert!(FACE_AIR_NOTE.starts_with(FACE_AIR_LEAD));
        assert_eq!(noted(12.0, &[]), vec![FACE_AIR_NOTE.to_owned()], "at the stock top: air");
        assert_eq!(noted(13.0, &[]), vec![FACE_AIR_NOTE.to_owned()], "over the stock top: air");
        let t = air_noted(pass(12.0), (Mode::Boundary, &face()), [&f, &[], &[]], 12.0, &geom());
        assert_eq!(air_noted(t, (Mode::Boundary, &face()), [&f, &[], &[]], 12.0, &geom()).notes.len(), 1, "once");
        assert!(noted(11.99, &[]).is_empty(), "0.01 into the stock cuts");
        // A kept part that stands over the stock top is material.
        let p = Point3::new;
        let tall = [Triangle::new(p(0.0, 0.0, 0.0), p(10.0, 0.0, 0.0), p(0.0, 10.0, 14.0))];
        assert!(noted(13.0, &tall).is_empty(), "the tall part is cut");
        // Another kind never gets the Face note.
        assert!(air_noted(pass(15.0), (Mode::Boundary, &finish()), [&f, &[], &[]], 12.0, &geom()).notes.is_empty());
    }
}
