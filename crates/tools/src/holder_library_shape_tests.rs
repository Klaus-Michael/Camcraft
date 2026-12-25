//! #4338: a user holder's shape reads back from each built-in holder
//! component, draws an outline never smaller than the steel it states,
//! reads back from its own outline, and refuses by name a value that
//! cannot describe steel.

use super::super::{library, Clamp, ER32, BT30, BT40, CAT40, SHRINK_TAPER};
use super::*;
use crate::component::ADAPTIVE_PORT;
use crate::component_geometry::ComponentBody;
use crate::spun::SpunPoint;

fn zr(g: &ComponentGeometry) -> Vec<(f64, f64)> {
    g.body().expect("a body").profile().points().iter().map(|p| (p.z, p.r)).collect()
}

fn close(a: &[(f64, f64)], b: &[(f64, f64)]) -> bool {
    let pts = |v: &[(f64, f64)]| settled(&v.iter().map(|&(z, r)| SpunPoint::line(z, r)).collect::<Vec<_>>());
    let (a, b) = (pts(a), pts(b));
    a.len() == b.len() && a.iter().zip(&b).all(|(p, q)| (p.0 - q.0).abs() < 1e-5 && (p.1 - q.1).abs() < 1e-5)
}

/// The outline's radius at height `z` (the larger one at a step).
fn radius_at(pts: &[(f64, f64)], z: f64) -> f64 {
    pts.windows(2)
        .filter(|w| w[0].0 <= z + 1e-9 && z <= w[1].0 + 1e-9)
        .map(|w| {
            if (w[1].0 - w[0].0).abs() < 1e-12 {
                w[0].1.max(w[1].1)
            } else {
                w[0].1 + (w[1].1 - w[0].1) * (z - w[0].0) / (w[1].0 - w[0].0)
            }
        })
        .fold(0.0, f64::max)
}

fn er32(taper: Taper, gauge_len: f64, nose_d: f64) -> HolderShape {
    HolderShape { taper, clamp: ShapeClamp::Er(ER32), bore: 0.0, gauge_len, nose_d, largest_d: nose_d }
}

#[test]
fn each_builtin_taper_holder_reads_back_as_its_shape() {
    let (mut n, mut covered) = (0, 0);
    for e in library() {
        let Some(taper) = e.taper else { continue };
        // The shape editor has no hydraulic kind: a hydraulic chuck's
        // straight body is its own outline, pinned in
        // holder_library_hydraulic_tests.rs (#3919 slice 9).
        if matches!(e.clamp, Clamp::Hydraulic { .. }) {
            continue;
        }
        let csw = match e.clamp {
            Clamp::DrillChuck { min_shank, max_shank, .. } => Ok(ConnectionCode::DrillChuck { min_shank, max_shank }),
            Clamp::Er(er) => ConnectionCode::parse(er.name),
            Clamp::Weldon { bore, .. } => ConnectionCode::parse(&format!("WELDON {bore}")),
            Clamp::Shrink { bore, .. } | Clamp::Hydraulic { bore, .. } => ConnectionCode::parse(&format!("CYL {bore}")),
        };
        let (Ok(mcs), Ok(csw)) = (ConnectionCode::parse(taper.name), csw) else { continue };
        let kind = ComponentKind::AdaptiveItem { mcs, csw };
        let g = ComponentGeometry::holder(&e, ADAPTIVE_PORT, e.gauge_len).expect("the library draws it");
        let Some(s) = HolderShape::of(&kind, &g, ADAPTIVE_PORT) else {
            // #4455: only a shrink-fit body that the flange envelope covers
            // does not read back - a wider body draws the same outline.
            let Clamp::Shrink { bore, nose_d, body_d } = e.clamp else { panic!("{} reads back", e.name()) };
            let wider = HolderShape { taper, clamp: ShapeClamp::Shrink, bore, gauge_len: e.gauge_len, nose_d, largest_d: body_d + 1.0 };
            assert!(close(&zr(&wider.geometry(ADAPTIVE_PORT).expect("draws")), &zr(&g)), "{}: not read back, but its body shows", e.name());
            covered += 1;
            continue;
        };
        assert_eq!(s.kind().expect("codes"), kind, "{}", e.name());
        assert!(close(&zr(&s.geometry(ADAPTIVE_PORT).expect("draws")), &zr(&g)), "{}: the same outline", e.name());
        assert!((s.gauge_len - e.gauge_len).abs() < 1e-9);
        // #4455: the library's own steel, also where the outline hides it.
        let (nose_d, largest_d) = match e.clamp {
            Clamp::Er(er) => (er.nut_d, er.nut_d),
            Clamp::Weldon { body_d, .. } => (body_d, body_d),
            Clamp::DrillChuck { nose_d, body_d, .. }
            | Clamp::Shrink { nose_d, body_d, .. }
            | Clamp::Hydraulic { nose_d, body_d, .. } => (nose_d, body_d),
        };
        assert!((s.nose_d - nose_d).abs() < 1e-9 && (s.largest_d - largest_d).abs() < 1e-9, "{}: the library's steel, not {s:?}", e.name());
        // An Apply of the values as read writes the outline the copy has.
        let (_, written) = s.component(ADAPTIVE_PORT).unwrap_or_else(|e2| panic!("{}: writes back: {e2}", e.name()));
        assert!(close(&zr(&written), &zr(&g)), "{}: an Apply keeps the outline", e.name());
        n += 1;
    }
    assert!(n > 50, "the built-in taper holders read back ({n})");
    assert!(covered > 0 && covered < n, "covered shrink-fit bodies: {covered}, read back: {n}");
}

#[test]
fn an_edited_outline_is_never_smaller_than_the_steel() {
    let mut shapes = Vec::new();
    for taper in [BT30, BT40, CAT40] {
        for gauge_len in [70.0, 95.0, 140.0] {
            for nose_d in [36.0, 50.0, 58.0, 72.0] {
                shapes.push(er32(taper, gauge_len, nose_d));
                shapes.push(HolderShape { clamp: ShapeClamp::Weldon, bore: 12.0, ..er32(taper, gauge_len, nose_d * 0.6) });
                shapes.push(HolderShape {
                    clamp: ShapeClamp::DrillChuck { min_shank: 1.0, max_shank: 13.0 },
                    nose_d,
                    largest_d: nose_d + 3.0,
                    ..er32(taper, gauge_len, nose_d)
                });
                for largest_d in [nose_d * 0.5, nose_d * 0.8, nose_d] {
                    shapes.push(HolderShape {
                        clamp: ShapeClamp::Shrink,
                        bore: 12.0,
                        nose_d: largest_d.min(nose_d * 0.5),
                        largest_d,
                        ..er32(taper, gauge_len, 0.0)
                    });
                }
            }
        }
    }
    let (mut checked, mut kept) = (0, 0);
    for s in shapes {
        let Ok(g) = s.geometry(ADAPTIVE_PORT) else { continue };
        let pts = zr(&g);
        let front = s.gauge_len - s.taper.front_face();
        let steps = 200;
        for i in 0..=steps {
            let z = front * f64::from(i) / f64::from(steps);
            let steel = match s.clamp {
                // An ER or Weldon body is its nose steel up to the flange.
                ShapeClamp::Er(_) | ShapeClamp::Weldon | ShapeClamp::DrillChuck { .. } => s.nose_d * 0.5,
                // A shrink nose widens at the outer taper to its body.
                ShapeClamp::Shrink => (s.nose_d * 0.5 + z * SHRINK_TAPER).min(s.largest_d * 0.5),
            };
            assert!(radius_at(&pts, z) >= steel - 1e-9, "{s:?}: radius {} < steel {steel} at z {z}", radius_at(&pts, z));
        }
        for i in 0..=20 {
            let z = front + (s.taper.flange_t) * f64::from(i) / 20.0;
            assert!(radius_at(&pts, z) >= s.taper.flange_d * 0.5 - 1e-9, "{s:?}: the flange at z {z}");
        }
        checked += 1;
        // The form reads back exactly what it wrote, or does not write it
        // (#4455): never a value smaller than the steel it was given.
        let kind = s.kind().expect("codes");
        match (s.component(ADAPTIVE_PORT), HolderShape::of(&kind, &g, ADAPTIVE_PORT)) {
            (Ok((_, written)), Some(back)) => {
                assert_eq!(written, g, "{s:?}: the form writes the shape's outline");
                assert!((back.largest_d - s.largest_d).abs() < 1e-6 && (back.nose_d - s.nose_d).abs() < 1e-6, "{s:?} reads back as {back:?}");
                kept += 1;
            }
            (Err(ShapeError::NotKept), None) => {}
            (w, b) => panic!("{s:?}: a write {w:?} and a read-back {b:?} that disagree"),
        }
    }
    assert!(checked > 60 && kept > 60, "shapes checked: {checked}, kept: {kept}");
}

#[test]
fn a_value_that_cannot_be_steel_is_refused_by_name() {
    let ok = er32(BT40, 70.0, 50.0);
    assert!(ok.entry().is_ok());
    let refused = |s: HolderShape| s.geometry(ADAPTIVE_PORT).expect_err("refused").to_string();
    assert!(refused(er32(BT40, 70.0, 20.0)).contains("nose diameter Ø20 mm must be larger than the Ø20 mm"));
    assert!(refused(er32(BT40, f64::NAN, 50.0)).contains("gauge length must be a positive number"));
    assert!(refused(HolderShape { largest_d: 60.0, ..ok }).contains("one body diameter"));
    assert!(refused(er32(BT40, 20.0, 50.0)).contains("gauge length is shorter than the flange and nose need"));
    let weldon = HolderShape { clamp: ShapeClamp::Weldon, bore: 16.0, nose_d: 16.0, largest_d: 16.0, ..ok };
    assert!(refused(weldon).contains("larger than the Ø16 mm it clamps"));
    let shrink = HolderShape { clamp: ShapeClamp::Shrink, bore: 12.0, nose_d: 24.0, largest_d: 20.0, ..ok };
    assert!(refused(shrink).contains("a shrink-fit body widens from its nose"));
    assert!(refused(HolderShape { bore: 500.0, nose_d: 600.0, largest_d: 600.0, ..shrink }).contains("larger than Ø200 mm"));
}

/// #4455: a shrink-fit body under the flange envelope shows nowhere in the
/// outline. The outline reads back as no form shape - never as the
/// narrowest body that draws it - and the form refuses to write it.
#[test]
fn a_body_the_flange_envelope_covers_is_not_read_back_smaller() {
    // BT40, Ø32 nose: the cone meets the flare under Ø44 at gauge 80.
    let hidden = HolderShape { taper: BT40, clamp: ShapeClamp::Shrink, bore: 20.0, gauge_len: 80.0, nose_d: 32.0, largest_d: 44.0 };
    let g = hidden.geometry(ADAPTIVE_PORT).expect("draws: the envelope covers the body");
    let wider = HolderShape { largest_d: 50.0, ..hidden }.geometry(ADAPTIVE_PORT).expect("draws");
    assert!(close(&zr(&g), &zr(&wider)), "a wider body draws the same outline");
    let kind = hidden.kind().expect("codes");
    assert_eq!(HolderShape::of(&kind, &g, ADAPTIVE_PORT), None, "the outline does not fix the body");
    assert_eq!(hidden.component(ADAPTIVE_PORT), Err(ShapeError::NotKept));
    assert!(ShapeError::NotKept.to_string().contains("give a longer gauge length"));
    // A longer gauge length shows the body: the form keeps it.
    let long = HolderShape { gauge_len: 120.0, ..hidden };
    let (_, g) = long.component(ADAPTIVE_PORT).expect("kept");
    assert_eq!(HolderShape::of(&kind, &g, ADAPTIVE_PORT), Some(long));
    // #4455: a library chuck whose body the envelope covers is no form
    // shape either. A user holder with a wider hidden body draws the same
    // outline, and the component records no source: a read-back of the
    // library's Ø42 would be smaller than that holder's steel.
    let lib = library()
        .into_iter()
        .find(|e| e.name() == "BT40 Shrink 20 mm")
        .expect("BT40 Shrink 20 mm");
    let lg = ComponentGeometry::holder(&lib, ADAPTIVE_PORT, lib.gauge_len).expect("draws");
    let back = HolderShape { gauge_len: lib.gauge_len, nose_d: 33.0, largest_d: 42.0, ..hidden };
    let look_alike = HolderShape { largest_d: 50.0, ..back }.geometry(ADAPTIVE_PORT).expect("draws");
    assert!(close(&zr(&look_alike), &zr(&lg)), "the Ø50 look-alike draws the library chuck's outline");
    assert_eq!(HolderShape::of(&kind, &lg, ADAPTIVE_PORT), None, "the library chuck is not read back as Ø42");
    assert_eq!(HolderShape::of(&kind, &look_alike, ADAPTIVE_PORT), None, "the look-alike is not read back as Ø42");
    assert_eq!(back.component(ADAPTIVE_PORT), Err(ShapeError::NotKept), "the form does not write the covered library body");
    let off = HolderShape { gauge_len: lib.gauge_len - 2.0, ..back };
    assert_eq!(off.component(ADAPTIVE_PORT), Err(ShapeError::NotKept), "a covered body off the library length is refused");
}

#[test]
fn an_outline_from_elsewhere_is_not_a_form_shape() {
    let kind = er32(BT40, 70.0, 50.0).kind().expect("codes");
    let p = SpunPoint::line;
    let body = ComponentBody::new(vec![p(0.0, 0.0), p(0.0, 30.0), p(70.0, 30.0), p(70.0, 0.0)], -70.0).expect("a body");
    let g = ComponentGeometry::axial(ADAPTIVE_PORT, 70.0, Some(body)).expect("geometry");
    assert_eq!(HolderShape::of(&kind, &g, ADAPTIVE_PORT), None);
    assert!(tapers().iter().any(|t| t.name == "BT40"));
}


#[test]
fn drill_chuck_refuses_an_invalid_range_or_steel_at_the_largest_shank() {
    let shape = |min_shank, max_shank| HolderShape {
        clamp: ShapeClamp::DrillChuck { min_shank, max_shank },
        nose_d: 50.0,
        largest_d: 52.0,
        ..er32(BT40, 132.0, 50.0)
    };
    let valid = shape(1.0, 13.0);
    assert_eq!(valid.clamps(), (1.0, 13.0));
    assert!(valid.component(ADAPTIVE_PORT).is_ok());
    for bad in [
        shape(0.0, 13.0),
        shape(1.0, 1.0),
        shape(13.0, 1.0),
        shape(f64::NAN, 13.0),
        shape(1.0, f64::INFINITY),
        HolderShape { nose_d: 13.0, ..valid },
        HolderShape { largest_d: 49.0, ..valid },
    ] {
        assert!(bad.component(ADAPTIVE_PORT).is_err(), "{bad:?}");
    }
}
