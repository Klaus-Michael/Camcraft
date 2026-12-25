//! #6120: unit tests pinning the built-in starter indexable milling catalog,
//! ISO 1832 decoded geometry, effective teeth calculation, nominal vs max
//! diameter basis, chip thinning, body material vs insert grade separation,
//! and group/per-seat assignment with incomplete and incompatible seat refusals.

use crate::component_fit::check_insert_fit;
use crate::indexable_catalog::{IndexableFamily, decode_insert, starter_bodies, starter_inserts};
use crate::milling_cutter::{
    BodyMaterial, DiameterBasis, MillingError, SeatAssignment, derive, derive_seats,
};
use crate::tools::{Tool, ToolKind, catalog};

fn base_mill() -> Tool {
    catalog()
        .into_iter()
        .map(|(_, t)| t)
        .find(|t| t.kind == ToolKind::EndMill)
        .unwrap_or_else(|| panic!("catalog has no end mill"))
}

#[test]
fn starter_catalog_has_four_families_with_three_inserts_each() {
    let bodies = starter_bodies().expect("starter bodies");
    let inserts = starter_inserts().expect("starter inserts");
    assert_eq!(
        bodies.len(),
        4,
        "expected four starter indexable milling families"
    );
    for family in IndexableFamily::ALL {
        let body = bodies
            .iter()
            .find(|b| b.family == family)
            .unwrap_or_else(|| panic!("missing starter body for {family:?}"));
        let fam_inserts: Vec<_> = inserts.iter().filter(|i| i.family == family).collect();
        assert!(
            (2..=3).contains(&fam_inserts.len()),
            "{family:?}: expected 2-3 inserts, got {}",
            fam_inserts.len()
        );
        for ins in fam_inserts {
            let spec = ins
                .component
                .insert()
                .unwrap_or_else(|| panic!("not an insert: {}", ins.component.id()));
            let decoded = decode_insert(spec);
            assert!(
                decoded.edge_length_mm > 0.0,
                "edge length decoded for {}",
                decoded.code
            );
            check_insert_fit(&body.component, "CSW1", &ins.component).unwrap_or_else(|e| {
                panic!(
                    "starter insert {} must fit {}: {e}",
                    ins.component.id(),
                    body.component.id()
                )
            });
            let cutter = derive(&body.component, &body.milling, &ins.component)
                .unwrap_or_else(|e| panic!("derive failed for {}: {e}", ins.component.id()));
            let mut tool = cutter
                .tool(&base_mill())
                .unwrap_or_else(|e| panic!("tool failed: {e}"));
            if let Some(f) = tool.indexable.as_mut() {
                f.insert_grade = Some(ins.insert_grade.to_owned());
            }
            assert_eq!(
                tool.why_not_sane(),
                None,
                "derived tool must be sane for {}",
                ins.component.id()
            );
            let facts = tool.indexable.as_ref().expect("indexable facts populated");
            assert_eq!(
                facts.body_material.as_deref(),
                Some(BodyMaterial::AlloySteel.label())
            );
            assert_eq!(facts.insert_grade.as_deref(), Some(ins.insert_grade));
            assert_ne!(
                facts.body_material, facts.insert_grade,
                "body material and insert grade stay separate"
            );
        }
    }
}

#[test]
fn effective_teeth_and_diameter_basis_and_chip_thinning() {
    let bodies = starter_bodies().expect("starter bodies");
    let inserts = starter_inserts().expect("starter inserts");

    // 45-degree face mill with 4-sided SEHT120408 inserts on 4 seats -> 4 teeth, not 16.
    let face = bodies
        .iter()
        .find(|b| b.family == IndexableFamily::FaceMill45)
        .expect("face mill");
    let seht = inserts
        .iter()
        .find(|i| i.component.id().contains("SEHT120408"))
        .expect("SEHT120408");
    let mut face_spec = face.milling;
    face_spec.seat_count = Some(4);
    let cutter = derive(&face.component, &face_spec, &seht.component).expect("derive face mill");
    let facts = cutter.facts(Some(seht.insert_grade.to_owned()));
    assert_eq!(
        cutter.flutes, 4,
        "4 seats x 4-sided inserts = 4 effective teeth, not 16"
    );
    assert_eq!(facts.effective_teeth(), 4);
    assert_eq!(facts.nominal_diameter, 50.0);
    assert!(
        facts.max_diameter > facts.nominal_diameter,
        "45-deg edge sweeps wider than DC"
    );
    assert_eq!(facts.diameter_basis, DiameterBasis::Max);
    assert!(!facts.can_cut_square_shoulder());
    let ctf = facts.chip_thinning_factor().expect("chip thinning factor");
    assert!(
        (ctf - 2.0_f64.sqrt()).abs() < 1e-6,
        "1/sin(45 deg) = sqrt(2), got {ctf}"
    );
    assert!((facts.adjusted_feed_per_tooth(0.1) - 0.1 * 2.0_f64.sqrt()).abs() < 1e-6);

    // 90-degree square-shoulder mill: nominal == max, chip thinning == 1.0, can cut square wall.
    let sq = bodies
        .iter()
        .find(|b| b.family == IndexableFamily::SquareShoulder90)
        .expect("shoulder mill");
    let apmt = inserts
        .iter()
        .find(|i| i.component.id().contains("APMT113508"))
        .expect("APMT113508");
    let sq_cutter =
        derive(&sq.component, &sq.milling, &apmt.component).expect("derive shoulder mill");
    let sq_facts = sq_cutter.facts(Some(apmt.insert_grade.to_owned()));
    assert_eq!(sq_facts.diameter_basis, DiameterBasis::Nominal);
    assert_eq!(sq_facts.nominal_diameter, sq_facts.max_diameter);
    assert!(sq_facts.can_cut_square_shoulder());
    assert!((sq_facts.chip_thinning_factor().expect("90 deg factor") - 1.0).abs() < 1e-9);

    // Round-insert mill: cuts as BullNose with corner radius = half insert diameter (6 mm).
    let rnd = bodies
        .iter()
        .find(|b| b.family == IndexableFamily::RoundInsert)
        .expect("round mill");
    let rpmt = inserts
        .iter()
        .find(|i| i.component.id().contains("RPMT1204M0-PM"))
        .expect("RPMT1204M0-PM");
    let rnd_cutter =
        derive(&rnd.component, &rnd.milling, &rpmt.component).expect("derive round mill");
    assert_eq!(rnd_cutter.kind, ToolKind::BullNose);
    assert!((rnd_cutter.corner_r - 6.0).abs() < 1e-9);
    assert!((rnd_cutter.flute_len - 5.0).abs() < 1e-9);
}

/// #8127: the width a Face pass clears is read at the tip plane, never at
/// the top of the cut where a lead angle sweeps the tool wider.
#[test]
fn face_width_is_dc_less_two_corner_radii() {
    let (bodies, inserts) = (starter_bodies().expect("bodies"), starter_inserts().expect("inserts"));
    for (family, insert, want) in [
        (IndexableFamily::FaceMill45, "SEHT120408", 48.4),
        (IndexableFamily::FaceMill45, "SEKT1204AF", 50.0),
        (IndexableFamily::HighFeed, "WNMU060408", 30.4),
        (IndexableFamily::SquareShoulder90, "APMT113508", 23.4),
        (IndexableFamily::RoundInsert, "RPMT1204M0-PM", 20.0),
    ] {
        let body = bodies.iter().find(|b| b.family == family).expect("body");
        let ins = inserts.iter().find(|i| i.component.id().contains(insert)).expect("insert");
        let tool = derive(&body.component, &body.milling, &ins.component).expect("derive").tool(&base_mill()).expect("tool");
        assert!((tool.face_width() - want).abs() < 1e-9, "{insert}: {} of {}", tool.face_width(), tool.diameter);
    }
    let em = base_mill();
    assert_eq!(em.face_width(), em.diameter, "a square end mill clears its diameter");
    let bull = Tool { kind: ToolKind::BullNose, diameter: 10.0, corner_r: 1.0, ..base_mill() };
    assert_eq!(bull.face_width(), 8.0);
    assert_eq!(Tool { kind: ToolKind::BallNose, ..base_mill() }.face_width(), 0.0, "a ball has no flat");
}

#[test]
fn group_assignment_per_seat_override_and_refusals() {
    let bodies = starter_bodies().expect("starter bodies");
    let inserts = starter_inserts().expect("starter inserts");
    let face = bodies
        .iter()
        .find(|b| b.family == IndexableFamily::FaceMill45)
        .expect("face mill");
    let seht = inserts
        .iter()
        .find(|i| i.component.id().contains("SEHT120408"))
        .expect("SEHT120408");
    let sekt = inserts
        .iter()
        .find(|i| i.component.id().contains("SEKT1204AF"))
        .expect("SEKT1204AF");
    let apmt = inserts
        .iter()
        .find(|i| i.component.id().contains("APMT113508"))
        .expect("APMT113508");

    // 1. Uniform group assignment across 5 seats.
    let uniform = derive_seats(
        &face.component,
        &face.milling,
        &SeatAssignment::uniform(&seht.component),
    )
    .expect("uniform group assignment");
    assert_eq!(uniform.flutes, 5);
    assert!((uniform.corner_r - 0.8).abs() < 1e-9);

    // 2. Per-seat override: wiper facet on CSW1_1, SEHT120408 on CSW1_2..5 -> corner_r = 0.0,
    //    and conservative lead/ramp/engaged-edge limits stay intact.
    let with_wiper =
        SeatAssignment::uniform(&seht.component).with_override("CSW1_1", Some(&sekt.component));
    let mixed = derive_seats(&face.component, &face.milling, &with_wiper).expect("wiper override");
    assert_eq!(mixed.flutes, 5);
    assert_eq!(mixed.occupied_seats, 5);
    assert_eq!(mixed.engaged_edges_per_insert, 1);
    assert_eq!(mixed.lead_angle_deg, Some(45.0));
    assert_eq!(mixed.max_ramp_angle_deg, Some(0.0));
    assert!(!mixed.center_cutting);
    assert!(
        (mixed.corner_r - 0.0).abs() < 1e-9,
        "wiper facet reduces combined corner_r to 0.0"
    );

    // 3. Incomplete seat (no group insert) is refused by name.
    let empty = derive_seats(&face.component, &face.milling, &SeatAssignment::default());
    assert!(
        matches!(empty, Err(MillingError::IncompleteSeat { ref port, .. }) if port == "CSW1_1"),
        "{empty:?}"
    );

    // 4. Incomplete seat via per-seat override = None is refused by name.
    let missing_seat = SeatAssignment::uniform(&seht.component).with_override("CSW1_3", None);
    let err = derive_seats(&face.component, &face.milling, &missing_seat);
    assert!(
        matches!(err, Err(MillingError::IncompleteSeat { ref port, .. }) if port == "CSW1_3"),
        "{err:?}"
    );

    // 5. Incompatible insert on a single overridden seat is refused by name.
    let bad_seat =
        SeatAssignment::uniform(&seht.component).with_override("CSW1_2", Some(&apmt.component));
    let err = derive_seats(&face.component, &face.milling, &bad_seat);
    assert!(matches!(err, Err(MillingError::Fit(_))), "{err:?}");

    // 6. Seat count above MAX_SEATS is refused before seat-label allocation.
    let mut huge = face.milling;
    huge.seat_count = Some(u32::MAX);
    let err = derive_seats(
        &face.component,
        &huge,
        &SeatAssignment::uniform(&seht.component),
    );
    assert!(matches!(err, Err(MillingError::TooManySeats { .. })), "{err:?}");
}
