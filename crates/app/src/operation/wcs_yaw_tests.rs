//! PR #2136: frame-carry pins for current-main edge-break volumes.
//! Gate map: covers app::operation::wcs_yaw.

use super::{Rot2, WcsYaw};
use crate::cl::{BreakFrame, BreakProfile, EdgeBreak, EdgeBreakVolume, Toolpath};
use crate::geometry::Point3;
use crate::operation::{Height, OpParams, generate, predrilled_typed};

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} != {b}");
}

#[test]
fn wcs_yaw_carries_edge_break_volume_frames_and_profile() {
    let yaw = WcsYaw { origin: [11.25, -7.5], yaw_rad: 30_f64.to_radians() };
    let r = Rot2::new(yaw.origin, yaw.yaw_rad);
    let (s, c) = yaw.yaw_rad.sin_cos();
    let h = std::f64::consts::FRAC_1_SQRT_2;
    for profile in [BreakProfile::Flat, BreakProfile::ConcaveBall { radius: 2.0 }, BreakProfile::ConvexRound { radius: 2.0 }] {
        let edge_break = EdgeBreak {
            edge: vec![Point3::new(2.0, 1.0, 3.0), Point3::new(6.0, 1.0, 3.0)],
            depth: 0.4,
            slope: 0.0,
            volume: Some(EdgeBreakVolume {
                width: 1.0,
                frames: vec![BreakFrame { outward: [0.0, h, h], across: [0.0, h, -h] }],
                profile,
            }),
        };
        assert!(edge_break.is_sane());
        let path = Toolpath { breaks: vec![edge_break.clone()], ..Default::default() };
        let carried = yaw.exit_path(&path, 0.01);
        let b = &carried.breaks[0];
        assert!(b.is_sane(), "carried frames must remain orthogonal to the rotated edge");
        assert_eq!(b.depth, edge_break.depth);
        assert_eq!(b.slope, edge_break.slope);
        assert_eq!(b.edge, edge_break.edge.iter().map(|p| r.p3(*p)).collect::<Vec<_>>());
        let v = b.volume.as_ref().expect("framed cap is preserved");
        assert_eq!(v.width, 1.0);
        assert_eq!(v.profile, profile);
        assert_eq!(v.frames.len(), 1);
        for (got, want) in v.frames[0].outward.into_iter().zip([-h * s, h * c, h]) { close(got, want); }
        for (got, want) in v.frames[0].across.into_iter().zip([-h * s, h * c, -h]) { close(got, want); }
        let p = Point3::new(4.0, 1.0, 3.0);
        let q = r.p3(p);
        let before = edge_break.floor_below(p.x, p.y, p.z).expect("fixture grants edge credit");
        let after = b.floor_below(q.x, q.y, q.z).expect("rotation preserves edge credit");
        close(before, after);
        // The caller's record remains owned and unchanged.
        assert_eq!(path.breaks[0], edge_break);
    }
}

#[test]
fn wcs_yaw_preserves_legacy_edge_break_without_volume() {
    let yaw = WcsYaw { origin: [11.25, -7.5], yaw_rad: -37_f64.to_radians() };
    let r = Rot2::new(yaw.origin, yaw.yaw_rad);
    let b = EdgeBreak {
        edge: vec![Point3::new(2.0, 1.0, 3.0), Point3::new(6.0, 1.0, 3.0)],
        depth: 0.4, slope: 1.0, volume: None,
    };
    let path = Toolpath { breaks: vec![b.clone()], ..Default::default() };
    let carried = yaw.exit_path(&path, 0.01);
    let got = &carried.breaks[0];
    assert!(got.is_sane());
    assert_eq!(got.volume, None);
    assert_eq!((got.depth, got.slope), (b.depth, b.slope));
    let p = Point3::new(4.0, 1.2, 3.0);
    let q = r.p3(p);
    close(b.floor_below(p.x, p.y, p.z).unwrap(), got.floor_below(q.x, q.y, q.z).unwrap());
}

#[test]
fn wcs_yaw_rotates_avoid_spec_into_wgen_and_restores_saved_s() {
    let yaw = WcsYaw { origin: [25.0, -15.0], yaw_rad: 30_f64.to_radians() };
    let r_enter = Rot2::new(yaw.origin, -yaw.yaw_rad);
    let tri = crate::geometry::Triangle::new(
        Point3::new(38.0, -6.0, 24.0),
        Point3::new(50.0, -6.0, 24.0),
        Point3::new(50.0, 6.0, 24.0),
    );
    let edge = ([38.0, -6.0, 24.0], [50.0, 6.0, 24.0]);
    let orig_spec = crate::verify::AvoidSpec {
        items: vec![crate::verify::AvoidItem { label: "tower face".into(), tris: vec![tri], edges: vec![edge] }],
        cutter: crate::verify::Cutter {
            radius: 3.0, corner_r: 0.0, tip_angle: 0.0, flute_len: 15.0, shank_radius: 6.0,
            shank_len: 12.0, holder_radius: 14.0, holder_len: 20.0, body: None, neck: None, undercut: None, pilot: None, outline: None,
        },
        clearance: 1.5,
    };
    let mut avoid_spec = Some(orig_spec.clone());
    let mut mat = super::Material {
        facets: Vec::new(),
        bodies: Vec::new(),
        top: 10.0,
        excess: 0.0,
        file_tolerance: false,
    };
    let mut sf = None;
    let mut sa = None;
    let mut pr = None;
    let mut cs = None;
    let mut sc = None;
    let mut sm = None;
    let mut dc = None;
    let mut sb = None;
    let mut prior = None;
    let mut drills = Vec::new();
    let mut keep = Vec::new();
    let mut neigh = Vec::new();
    let mut area = None;
    let mut params = OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        stepover: 4.0,
        clearance_z: Height::fixed(35.0),
        cut_z: Height::fixed(20.0),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    };
    let saved = yaw
        .enter(
            &mut mat, &mut sf, &mut sa, &mut pr, &mut cs, &mut sc, &mut sm, &mut dc, &mut sb,
            &mut prior, &mut drills, &mut keep, &mut neigh, &mut area, &mut avoid_spec, &mut params,
        )
        .expect("enter W_gen");
    assert_eq!(saved.avoid_spec.as_ref(), Some(&orig_spec), "SavedS keeps original Setup S avoid_spec");
    let rot_spec = avoid_spec.as_ref().expect("rotated avoid_spec");
    let got_tri = &rot_spec.items[0].tris[0];
    let want_a = r_enter.p3(tri.a);
    let want_b = r_enter.p3(tri.b);
    let want_c = r_enter.p3(tri.c);
    close(got_tri.a.x, want_a.x);
    close(got_tri.a.y, want_a.y);
    close(got_tri.b.x, want_b.x);
    close(got_tri.c.y, want_c.y);
    let (ge0, ge1) = rot_spec.items[0].edges[0];
    let we0 = r_enter.p3(Point3::new(edge.0[0], edge.0[1], edge.0[2]));
    let we1 = r_enter.p3(Point3::new(edge.1[0], edge.1[1], edge.1[2]));
    close(ge0[0], we0.x);
    close(ge0[1], we0.y);
    close(ge1[0], we1.x);
    close(ge1[1], we1.y);

    // Typed pre-drilled entry point (Setup S) maps into W_gen when checking avoid_spec in W_gen.
    let approach_hit = crate::links::Approach {
        predrilled: true,
        typed_hole: Some(crate::links::TypedHole { x: 44.0, y: 0.0, diameter: 8.0, bottom_z: 10.0, exists: true }),
        ..Default::default()
    };
    let hit_err = predrilled_typed::clear_of_avoid(&approach_hit, avoid_spec.as_ref(), 10.0, 35.0, Some(yaw))
        .expect_err("typed hole on tower in S must be refused against W_gen avoid_spec");
    assert!(hit_err.contains("44.000, 0.000") && hit_err.contains("tower face"), "{hit_err}");

    let approach_clear = crate::links::Approach {
        predrilled: true,
        typed_hole: Some(crate::links::TypedHole { x: 10.0, y: -25.0, diameter: 8.0, bottom_z: 10.0, exists: true }),
        ..Default::default()
    };
    predrilled_typed::clear_of_avoid(&approach_clear, avoid_spec.as_ref(), 10.0, 35.0, Some(yaw))
        .expect("typed hole clear of tower in S must pass against W_gen avoid_spec");
}

#[test]
fn drop_stay_clear_notes_removes_contradictory_clause() {
    let mut notes = vec![
        "Do not touch (tower face): skipped or trimmed blocked contour portion(s); remaining path stays clear".to_owned(),
        "other note".to_owned(),
    ];
    generate::drop_stay_clear_notes(&mut notes);
    assert_eq!(notes[0], "Do not touch (tower face): skipped or trimmed blocked contour portion(s)");
    assert!(!notes[0].contains("remaining path stays clear"));
    assert_eq!(notes[1], "other note");
}
