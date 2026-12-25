//! #8368 pins: a lower level's stand-in axial dive on the bore side lands
//! only in a column the level above opened (`opened_dive`), the first
//! engagement asks no proof, and no rapid cuts the stock. The height grid
//! and the issue's input are the parent module's.
//! Provenance: our own height-grid reading of the path; no vendor material
//! consulted.

use super::*;
#[test]
fn the_thin_last_level_dives_in_a_column_the_level_above_opened_and_rapids_stop_above_the_stock() {
    let p = params(Some(Entry3D::Arc), 5.0, 16.0);
    let tp = contour(&region(), &p).expect("contour");
    assert_eq!(crate::approach::refusal(&tp), None, "the lead-in's column is proved: not refused");
    let i = tp
        .moves
        .iter()
        .position(|m| m.kind == MoveKind::Plunge && (m.to.z - 16.0).abs() < 1e-9)
        .expect("the last level's first dive");
    let dive = &tp.moves[i];
    let at = Point2::new(dive.to.x, dive.to.y);
    assert!(
        crate::plunge_law::disc_cleared(&tp.moves[..i], at, 16.5, p.tool_diameter * 0.5),
        "the dive at ({:.3}, {:.3}) lands in a column the level above cleared to 16.5",
        at.x,
        at.y
    );
    assert!(!tp.moves.iter().any(|m| m.kind == MoveKind::Plunge && (m.to.x - 3.45).abs() < 0.1 && m.to.z < 16.5));
    // No rapid cuts the stock: the dive's rapid stops over the level above.
    let (k, d, _) = deepest(&tp, &p, |k| k == MoveKind::Rapid);
    assert!(d <= 0.05, "rapid {k} cuts {d:.3} mm of stock");
    assert!(dive.from.z > 16.5, "the plunge starts over the level above");
}

#[test]
fn a_stand_in_dive_in_a_column_an_earlier_dive_opened_is_not_refused() {
    // D4, stepdown 3, 1.5 mm carried, Arc lead, Retract level link,
    // blended: every lower level's stand-in dive lands on the axis the
    // level above dived on (one stepdown of stock, as on main).
    let mut p = carried(Some(Entry3D::Arc), 3.0, 29.6, 1.5);
    p.tool_diameter = 4.0;
    p.lead = Lead::Arc { radius: 3.0 };
    p.links.level = Link::Retract;
    p.blend_turns = true;
    let tp = contour(&region(), &p).expect("contour");
    assert_eq!(crate::approach::refusal(&tp), None);
    assert_every_move_within_one_stepdown(&p);
}

#[test]
fn the_first_engagements_stand_in_dive_asks_no_proof() {
    // D4, Ramp entry, no transition, Retract level link, climb: the ramp's
    // chord is blocked on the first level, and its stand-in dive meets the
    // first level's stock only - nothing was cut above it, and it is not
    // refused.
    let mut p = tool_params(None, 4.0, 24.3, 4.0);
    p.entry = Entry3D::Ramp;
    p.links.level = Link::Retract;
    p.climb = true;
    let tp = contour(&region(), &p).expect("contour");
    assert!(tp.notes.iter().any(|n| n.contains("chord is blocked - axial dive on the floor instead")));
    assert_every_move_within_one_stepdown(&p);
}

#[test]
fn a_lower_levels_stand_in_dive_lands_only_in_a_column_the_level_above_opened() {
    use super::super::opened_dive;
    use crate::approach::{CONTOUR_DIVE_REFUSAL, refusal};
    use crate::cl::PathBuilder;
    let (r, z, above) = (3.0, 28.5, 32.5);
    let (d, e2) = (Point2::new(30.0, 12.0), Point2::new(10.0, 12.0));
    // Straight feeds through each `(point, plane)`, then the dive's choice
    // for a level whose level above stands at `at`.
    let pick = |cuts: &[(Point2, f64)], at: Option<f64>| {
        let mut b = PathBuilder::new(Point3::new(0.0, 0.0, 46.5));
        for &(q, cz) in cuts {
            b.push(MoveKind::Rapid, Point3::new(q.x - 4.0, q.y, 46.5), None);
            b.push(MoveKind::Plunge, Point3::new(q.x - 4.0, q.y, cz), Some(300.0));
            b.push(MoveKind::Feed, Point3::new(q.x + 4.0, q.y, cz), Some(1000.0));
        }
        let got = opened_dive(&mut b, d, e2, z, at, r);
        let mut tp = b.finish();
        tp.notes.retain(|n| n.starts_with(CONTOUR_DIVE_REFUSAL));
        (got, refusal(&tp).is_some())
    };
    // The room's point is kept where the level above cleared it.
    assert_eq!(pick(&[(d, above), (e2, above)], Some(above)), (d, false));
    // Or where an earlier dive stood on that axis at the level above.
    let dived = |at_z: f64| {
        let mut b = PathBuilder::new(Point3::new(d.x, d.y, 46.5));
        b.push(MoveKind::Plunge, Point3::new(d.x, d.y, at_z), Some(300.0));
        b.push(MoveKind::Feed, Point3::new(d.x + 1.0, d.y, at_z), Some(1000.0));
        let got = opened_dive(&mut b, d, e2, z, Some(above), r);
        (got, b.notes().iter().any(|n| n.starts_with(CONTOUR_DIVE_REFUSAL)))
    };
    assert_eq!(dived(above), (d, false));
    assert_eq!(dived(above + 0.5), (d, true), "a dive that stopped higher opened less");
    // A rapid that ended on that axis at the level above cut nothing: no proof.
    let mut b = PathBuilder::new(Point3::new(d.x, d.y, 46.5));
    b.push(MoveKind::Rapid, Point3::new(d.x, d.y, above), None);
    let got = opened_dive(&mut b, d, e2, z, Some(above), r);
    assert_eq!((got, b.notes().iter().any(|n| n.starts_with(CONTOUR_DIVE_REFUSAL))), (d, true), "a rapid opens no column");
    // Else the lead-in's start, where the level above cleared it.
    assert_eq!(pick(&[(e2, above)], Some(above)), (e2, false));
    assert_eq!(pick(&[(d, above + 4.0), (e2, above)], Some(above)), (e2, false));
    // Neither cleared to the level above: refused by name.
    assert_eq!(pick(&[], Some(above)), (d, true));
    assert_eq!(pick(&[(d, above + 4.0), (e2, above + 4.0)], Some(above)), (d, true));
    // The path's first engagement: the room's point, no proof asked.
    assert_eq!(pick(&[], None), (d, false));
}
