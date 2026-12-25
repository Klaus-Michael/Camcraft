//! #5143: the one unit rule of `camcraft_geometry::drawing`, pinned against the rule of each
//! import path of today: the DXF sketch (`SketchData::from_dxf`), the fixture profile
//! (`dxf_profile`, #4711 and #6559) and the SVG sketch (`svg::parse`, `SizeStated`). The cases
//! include the unit table of the #5143 thread: a 20 x 10 rectangle, `$INSUNITS` 6, 4 and 0,
//! with and without a call unit. Also the overflow refusal, the curve bound and the tolerance
//! presets.
//! Provenance: hand-built drawings from the Autodesk DXF group codes and the W3C SVG grammar.

use camcraft_geometry::dxf;
use camcraft_geometry::drawing::{
    Drawing, DrawingTolerances, Entity2D, LayeredEntity, ResolvedUnits, Unit, UnitError, UnitPolicy,
    Units, resolve_units, scale_to_mm,
};
use camcraft_geometry::dxf_profile::extruded_from_dxf_with_units;
use camcraft_geometry::geo2d::Point2;
use camcraft_geometry::sketch_data::{SketchData, SketchError, SourceUnits};
use camcraft_geometry::{sketch_chains, svg};

/// A closed 20 x 10 rectangle on layer `PROFILE`; `code` is `$INSUNITS`, `None` leaves the
/// HEADER out.
fn rect_dxf(code: Option<i32>) -> String {
    let header = code.map_or(String::new(), |c| {
        format!("0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n{c}\n0\nENDSEC\n")
    });
    format!(
        "{header}0\nSECTION\n2\nENTITIES\n0\nLWPOLYLINE\n8\nPROFILE\n90\n4\n70\n1\n\
         10\n0\n20\n0\n10\n20\n20\n0\n10\n20\n20\n10\n10\n0\n20\n10\n0\nENDSEC\n0\nEOF\n"
    )
}

/// The file units of the table, an inch file, and an unsupported code.
const FILE_CODES: [Option<i32>; 6] = [Some(6), Some(4), Some(0), None, Some(1), Some(99)];
const CALLS: [Option<Unit>; 3] = [None, Some(Unit::Millimeters), Some(Unit::Inches)];

fn resolved(
    code: Option<i32>,
    call: Option<Unit>,
    policy: UnitPolicy,
) -> (Drawing, Result<ResolvedUnits, UnitError>) {
    let doc = dxf::parse(rect_dxf(code).as_bytes()).expect("the rectangle reads");
    let units = resolve_units(&doc, call, policy);
    (doc, units)
}

#[test]
fn caller_wins_reads_each_case_as_the_dxf_sketch_does() {
    for code in FILE_CODES {
        for call in CALLS {
            let (doc, units) = resolved(code, call, UnitPolicy::CallerWins);
            let sketch = SketchData::from_dxf(doc.clone(), call, None);
            let case = format!("$INSUNITS {code:?}, call {call:?}");
            match (sketch, units) {
                (Ok(sketch), Ok(units)) => {
                    let expected = SourceUnits {
                        stated: units.file,
                        applied: units.applied,
                    };
                    assert_eq!(sketch.units(), expected, "{case}");
                    assert_eq!(
                        sketch.units().overridden(),
                        units.caller_unit_used(),
                        "{case}"
                    );
                    let mm = scale_to_mm(&doc, units).expect("finite");
                    assert_eq!(sketch.primitives(), mm.as_slice(), "{case}");
                }
                (
                    Err(SketchError::MissingUnits { width, height }),
                    Err(UnitError::Missing {
                        width: w,
                        height: h,
                    }),
                ) => {
                    assert_eq!((width, height), (w, h), "{case}");
                    assert_eq!((w, h), (20.0, 10.0), "{case}");
                }
                (
                    Err(SketchError::UnsupportedUnits { code: a }),
                    Err(UnitError::Unsupported { code: b }),
                ) => {
                    assert_eq!(a, b, "{case}");
                }
                (sketch, units) => {
                    panic!("{case}: the sketch gives {sketch:?}, the rule {units:?}")
                }
            }
        }
    }
    // The first row of the table: a metres file and a millimetre call read as 20 x 10 mm.
    let (_, units) = resolved(Some(6), Some(Unit::Millimeters), UnitPolicy::CallerWins);
    assert_eq!(units.map(|u| u.applied), Ok(Unit::Millimeters));
}

#[test]
fn file_wins_reads_each_case_as_the_fixture_profile_does() {
    for code in FILE_CODES {
        for call in CALLS {
            let (_, units) = resolved(code, call, UnitPolicy::FileWins);
            let profile = extruded_from_dxf_with_units(rect_dxf(code).as_bytes(), Some(10.0), call);
            let case = format!("$INSUNITS {code:?}, call {call:?}");
            match (profile, units) {
                (Ok((profile, _)), Ok(units)) => {
                    let width = profile.points.iter().map(|p| p.u).fold(f64::MIN, f64::max);
                    assert!(
                        (width - 20.0 * units.mm_per_unit()).abs() < 1e-9,
                        "{case}: {width}"
                    );
                }
                (Err(e), Err(conflict @ UnitError::Conflict { .. })) => {
                    assert_eq!(e.to_string(), conflict.to_string(), "{case}");
                }
                (Err(e), Err(UnitError::Missing { .. })) => {
                    assert!(e.to_string().contains("states no units"), "{case}: {e}");
                }
                (Err(e), Err(UnitError::Unsupported { code })) => {
                    assert!(
                        e.to_string().contains(&format!("code {code}")),
                        "{case}: {e}"
                    );
                }
                (profile, units) => {
                    panic!("{case}: the profile gives {profile:?}, the rule {units:?}")
                }
            }
        }
    }
    // The first row of the table is refused by name (#6559); without a call unit the file wins.
    let (_, units) = resolved(Some(6), Some(Unit::Millimeters), UnitPolicy::FileWins);
    assert_eq!(
        units,
        Err(UnitError::Conflict {
            file: Unit::Meters,
            call: Unit::Millimeters
        })
    );
    let (_, units) = resolved(Some(6), None, UnitPolicy::FileWins);
    assert_eq!(units.map(|u| u.mm_per_unit()), Ok(1000.0));
}

#[test]
fn refuse_both_reads_each_case_as_the_svg_sketch_does() {
    let rect = r#"<rect x="0" y="0" width="20" height="10"/></svg>"#;
    let sized = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="20mm" height="10mm" viewBox="0 0 20 10">{rect}"#
    );
    let bare = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 10">{rect}"#);
    for text in [sized, bare] {
        let doc = svg::parse(text.as_bytes(), None).expect("the SVG reads");
        for call in CALLS {
            let units = resolve_units(&doc, call, UnitPolicy::RefuseBoth);
            let sketch = svg::parse(text.as_bytes(), call)
                .map_err(|e| e.to_string())
                .and_then(|d| SketchData::from_dxf(d, call, None).map_err(|e| e.to_string()));
            let case = format!("{:?}, call {call:?}", doc.units);
            match (sketch, units) {
                (Ok(sketch), Ok(units)) => {
                    assert_eq!(sketch.units().applied, units.applied, "{case}")
                }
                (Err(e), Err(UnitError::StatedTwice { .. })) => {
                    assert_eq!(e, svg::SvgError::SizeStated.to_string(), "{case}");
                }
                (Err(e), Err(UnitError::Missing { width, height })) => {
                    assert!(e.contains(&format!("{width} x {height}")), "{case}: {e}");
                }
                (sketch, units) => {
                    panic!("{case}: the sketch gives {sketch:?}, the rule {units:?}")
                }
            }
        }
    }
}

#[test]
fn each_supported_code_resolves_to_a_finite_positive_scale_in_each_policy() {
    for code in 1..=24 {
        let drawing = Drawing {
            units: Units::from_code(code),
            ..Drawing::default()
        };
        for policy in [
            UnitPolicy::FileWins,
            UnitPolicy::CallerWins,
            UnitPolicy::RefuseBoth,
        ] {
            let units = resolve_units(&drawing, None, policy).expect("a supported code");
            assert!(
                units.mm_per_unit().is_finite() && units.mm_per_unit() > 0.0,
                "{code}"
            );
            assert!(!units.caller_unit_used(), "{code}");
        }
    }
    let unitless = Drawing::default();
    let units =
        resolve_units(&unitless, Some(Unit::Inches), UnitPolicy::FileWins).expect("call unit");
    assert!(units.caller_unit_used() && units.mm_per_unit() == 25.4);
}

fn one(primitive: Entity2D) -> Drawing {
    Drawing {
        units: Units::Known(Unit::LightYears),
        primitives: vec![LayeredEntity {
            layer: "0".into(),
            primitive,
        }],
        ..Drawing::default()
    }
}

#[test]
fn scale_to_mm_refuses_a_coordinate_that_is_not_finite_in_millimetres() {
    let far = Point2::new(1e300, 0.0);
    let near = Point2::new(1.0, 2.0);
    let refused = [
        Entity2D::Line {
            start: near,
            end: far,
        },
        Entity2D::Arc {
            center: near,
            radius: 1e300,
            start_angle: 0.0,
            sweep_angle: 1.0,
        },
        Entity2D::Circle {
            center: far,
            radius: 1.0,
        },
    ];
    for primitive in refused {
        let drawing = one(primitive);
        let units = resolve_units(&drawing, None, UnitPolicy::FileWins).expect("light years");
        assert_eq!(
            scale_to_mm(&drawing, units),
            Err(UnitError::Overflow),
            "{:?}",
            drawing.primitives
        );
    }
    let drawing = one(Entity2D::Circle {
        center: near,
        radius: 1.0,
    });
    let units = resolve_units(&drawing, None, UnitPolicy::FileWins).expect("light years");
    let k = Unit::LightYears.millimeters_per_unit();
    let mm = scale_to_mm(&drawing, units).expect("finite");
    assert_eq!(
        mm[0].primitive,
        Entity2D::Circle {
            center: Point2::new(k, 2.0 * k),
            radius: k
        }
    );
}

#[test]
fn the_curve_bound_reads_the_curves_in_millimetres_as_the_dxf_sketch_does() {
    let mut doc = dxf::parse(rect_dxf(Some(1)).as_bytes()).expect("an inch rectangle");
    let units = resolve_units(&doc, None, UnitPolicy::CallerWins).expect("inches");
    let bound = DrawingTolerances::SKETCH;
    for used in [
        None,
        Some(1e-3 / 25.4),
        Some(1e-3),
        Some(f64::NAN),
        Some(0.0),
    ] {
        doc.curve_tolerance = used;
        let sketch = SketchData::from_dxf(doc.clone(), None, None);
        match (sketch, bound.check_curves(&doc, units)) {
            (Ok(_), Ok(())) => {}
            (
                Err(SketchError::CurveTolerance { used_mm: a }),
                Err(UnitError::CurveTolerance {
                    used_mm: b,
                    bound_mm,
                }),
            ) => {
                assert!(
                    a.to_bits() == b.to_bits() && bound_mm == dxf::CURVE_TOLERANCE_MM,
                    "{used:?}"
                );
            }
            (sketch, curves) => {
                panic!("{used:?}: the sketch gives {sketch:?}, the bound {curves:?}")
            }
        }
    }
    doc.curve_tolerance = Some(1e-3);
    assert!(matches!(
        bound.check_curves(&doc, units),
        Err(UnitError::CurveTolerance { .. })
    ));
}

#[test]
fn the_tolerance_presets_keep_the_values_of_today_and_validate() {
    use DrawingTolerances as T;
    assert_eq!(T::SKETCH.curve_mm, dxf::CURVE_TOLERANCE_MM);
    assert_eq!(T::SKETCH.join_mm, sketch_chains::DEFAULT_JOIN_TOLERANCE);
    assert_eq!(T::SVG_SKETCH.curve_mm, svg::CHORD_TOLERANCE_MM);
    // Private constants: boundary_chains TOUCH, dxf_profile JOIN_TOL and AXIS_TOL, and
    // tool_profile_dxf JOIN_TOL and AXIS_SNAP_TOL (camcraft-tools).
    assert_eq!((T::SKETCH.axis_mm, T::SKETCH.touch_mm), (1e-3, 1e-3));
    assert_eq!(
        (
            T::SVG_SKETCH.join_mm,
            T::SVG_SKETCH.axis_mm,
            T::SVG_SKETCH.touch_mm
        ),
        (0.01, 1e-3, 1e-3)
    );
    assert_eq!(
        T::FIXTURE_PROFILE,
        T {
            curve_mm: 1e-3,
            join_mm: 1e-3,
            axis_mm: 1e-3,
            touch_mm: 1e-3
        }
    );
    assert_eq!(
        T::TOOL_PROFILE,
        T {
            curve_mm: 1e-3,
            join_mm: 1e-4,
            axis_mm: 1e-5,
            touch_mm: 1e-3
        }
    );
    for preset in [
        T::SKETCH,
        T::SVG_SKETCH,
        T::FIXTURE_PROFILE,
        T::TOOL_PROFILE,
    ] {
        assert_eq!(preset.validate(), Ok(()));
    }
    type Field = fn(&mut T) -> &mut f64;
    let set: [(&str, Field); 4] = [
        ("curve_mm", |t| &mut t.curve_mm),
        ("join_mm", |t| &mut t.join_mm),
        ("axis_mm", |t| &mut t.axis_mm),
        ("touch_mm", |t| &mut t.touch_mm),
    ];
    for (name, field) in set {
        for bad in [0.0, -1e-3, f64::NAN, f64::INFINITY] {
            let mut t = T::SKETCH;
            *field(&mut t) = bad;
            let err = t.validate().expect_err("a bad tolerance");
            assert_eq!(err.name, name);
            assert!(err.value.to_bits() == bad.to_bits(), "{name} {bad}");
        }
    }
}
