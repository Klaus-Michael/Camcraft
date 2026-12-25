//! Open-contour control and wear cutter compensation (#5433): sided
//! open chains, open part runs, and sided stock runs record one
//! [`CompSpan`] per cut level under Perpendicular leads or Arc /
//! Tangential leads with straight extensions; un-sided centerlines and
//! invalid leads/corners are refused by name.
//!
//! Gate map: covers camcraft_motion::machining2d (contour_chain,
//! contour_comp_open, contour_comp_open_geom, contour_run_side,
//! contour_run_stock, contour_avoid_open), camcraft_motion::cl
//! (CompSpan), camcraft_motion::links.

use camcraft_motion::cl::{CompSide, MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::links::{Approach, Compensation, Link, Links};
use camcraft_motion::machining2d::{
    ContourParams, Lead, Side, contour_along_chain, contour_along_sided_chain, contour_open_run,
    contour_open_run_sided, offset_run_side, open_wall_at_leave,
};

fn pt(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn base_params(diam: f64, lead: Lead, ext: f64, climb: bool, comp: Compensation) -> ContourParams {
    ContourParams {
        tool_diameter: diam,
        stock_to_leave: 0.0,
        clearance_z: 10.0,
        retract_z: 5.0,
        top_z: 0.0,
        bottom_z: -4.0,
        stepdown: 2.0,
        feed: 600.0,
        plunge_feed: 150.0,
        climb,
        side: Side::Auto,
        lead,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: Links {
            approach: Approach {
                compensation: comp,
                ext_in: ext,
                ext_out: ext,
                ..Approach::DEFAULT
            },
            ..Links::PLANAR
        },
        picks: Default::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

fn cut_levels(t: &Toolpath) -> Vec<f64> {
    let mut zs: Vec<f64> = Vec::new();
    for m in &t.moves {
        if m.kind == MoveKind::Feed && (m.from.z - m.to.z).abs() < 1e-9 && !zs.contains(&m.to.z) {
            zs.push(m.to.z);
        }
    }
    zs
}

fn offset_climb(source: &[Point2], d: f64, tool_left: bool) -> Vec<Point2> {
    let mut ride = offset_run_side(source, d, tool_left).unwrap().unwrap();
    ride.reverse();
    ride
}

#[test]
fn open_wall_wear_and_control_with_perpendicular_leads_record_one_span_per_level() {
    let source = [pt(0.0, 0.0), pt(40.0, 0.0)];
    let r = 3.0;
    let ride = offset_climb(&source, r, true);
    let wall = open_wall_at_leave(&source, 0.0, true).unwrap();

    for climb in [true, false] {
        let want_side = if climb { CompSide::Left } else { CompSide::Right };
        let pw = base_params(6.0, Lead::Perpendicular { length: 5.0 }, 0.0, climb, Compensation::Wear);
        let wear = contour_along_sided_chain(&ride, None, &pw).expect("wear open wall");
        let pc = base_params(6.0, Lead::Perpendicular { length: 5.0 }, 0.0, climb, Compensation::Control);
        let ctrl = contour_along_sided_chain(&ride, Some(&wall), &pc).expect("control open wall");

        assert_eq!(wear.moves, ctrl.moves, "same centre path in wear and control");
        let zs = cut_levels(&wear);
        assert_eq!(zs.len(), 2);
        assert_eq!(wear.comps.len(), zs.len());
        assert_eq!(ctrl.comps.len(), zs.len());
        for (w, c) in wear.comps.iter().zip(&ctrl.comps) {
            assert!(w.wear && !c.wear);
            assert_eq!((w.side, w.first, w.last, w.radius), (want_side, c.first, c.last, r));
            assert!(w.is_sane(&wear.moves) && c.is_sane(&ctrl.moves));
            assert_eq!(w.programmed.as_slice(), &wear.moves[w.first..=w.last]);
            // Control programs the part wall Y=0 between the same lead start/end.
            assert_eq!(c.programmed.len(), 3, "engage + wall + cancel");
            assert!((c.programmed[1].from.y - 0.0).abs() < 1e-6);
            assert!((c.programmed[1].to.y - 0.0).abs() < 1e-6);
        }
    }
}

#[test]
fn narrow_open_u_slot_wear_and_control_work_with_arc_leads_and_straight_extensions() {
    // 8 mm wide 3-sided open U-slot finished with a 1/4" (6.35 mm, r = 3.175 mm) end mill.
    let source = [pt(131.0, 44.0), pt(95.0, 44.0), pt(95.0, 36.0), pt(131.0, 36.0)];
    let diam = 6.35;
    let r = diam * 0.5;
    let ride = offset_climb(&source, r, true);
    let wall = open_wall_at_leave(&source, 0.0, true).unwrap();

    for climb in [true, false] {
        let want_side = if climb { CompSide::Left } else { CompSide::Right };
        let pw = base_params(diam, Lead::Arc { radius: 4.0 }, 4.0, climb, Compensation::Wear);
        let wear = contour_along_sided_chain(&ride, None, &pw).expect("wear U-slot");
        let pc = base_params(diam, Lead::Arc { radius: 4.0 }, 4.0, climb, Compensation::Control);
        let ctrl = contour_along_sided_chain(&ride, Some(&wall), &pc).expect("control U-slot");

        assert_eq!(wear.moves, ctrl.moves);
        assert_eq!(wear.comps.len(), 2);
        assert_eq!(ctrl.comps.len(), 2);
        for (w, c) in wear.comps.iter().zip(&ctrl.comps) {
            assert!(w.wear && !c.wear);
            assert_eq!(w.side, want_side);
            assert_eq!(c.side, want_side);
            assert!(w.is_sane(&wear.moves) && c.is_sane(&ctrl.moves));
            // Engage & cancel are straight extensions; adjacent moves are tangent lead arcs.
            assert!(c.programmed[0].arc.is_none());
            assert!(c.programmed[1].arc.is_some(), "concentric lead-in arc");
            let n = c.programmed.len();
            assert!(c.programmed[n - 2].arc.is_some(), "concentric lead-out arc");
            assert!(c.programmed[n - 1].arc.is_none());
            // Concentric lead arcs have radius R_arc + r = 4.0 + 3.175 = 7.175 mm.
            let arc_in = c.programmed[1];
            let rad_in = arc_in.arc.unwrap().radius_sweep(arc_in.from, arc_in.to).0;
            assert!((rad_in - (4.0 + r)).abs() < 1e-4, "lead-in arc radius {rad_in}");
            let arc_out = c.programmed[n - 2];
            let rad_out = arc_out.arc.unwrap().radius_sweep(arc_out.from, arc_out.to).0;
            assert!((rad_out - (4.0 + r)).abs() < 1e-4, "lead-out arc radius {rad_out}");
        }
    }
}

#[test]
fn tangential_lead_with_extension_and_mixed_leads_work_under_wear_and_control() {
    let source = [pt(0.0, 0.0), pt(40.0, 0.0)];
    let r = 3.0;
    let ride = offset_climb(&source, r, true);
    let wall = open_wall_at_leave(&source, 0.0, true).unwrap();

    let mut p = base_params(6.0, Lead::Tangential { radius: 3.0 }, 4.0, true, Compensation::Control);
    let ctrl = contour_along_sided_chain(&ride, Some(&wall), &p).expect("tangential + ext");
    assert_eq!(ctrl.comps.len(), 2);
    assert!(ctrl.comps.iter().all(|c| c.is_sane(&ctrl.moves) && !c.wear));

    // Mixed: Arc + ext_in on entry, Perpendicular on exit.
    p.lead = Lead::Arc { radius: 4.0 };
    p.links.approach.lead_out = Some(Lead::Perpendicular { length: 5.0 });
    p.links.approach.ext_out = 0.0;
    let mixed = contour_along_sided_chain(&ride, Some(&wall), &p).expect("mixed leads");
    assert_eq!(mixed.comps.len(), 2);
    assert!(mixed.comps.iter().all(|c| c.is_sane(&mixed.moves)));
}

#[test]
fn open_part_run_and_stock_run_support_wear_and_control_and_refuse_air_centerline() {
    let block = Region::new(vec![Loop::new(vec![pt(0.0, 0.0), pt(40.0, 0.0), pt(40.0, 30.0), pt(0.0, 30.0)]).unwrap()]).unwrap();
    let north_edge = [pt(0.0, 30.0), pt(40.0, 30.0)];
    let sec = |_z: f64| Ok(Some(block.clone()));
    let empty = |_z: f64| Ok(None);

    for comp in [Compensation::Wear, Compensation::Control] {
        let p = base_params(6.0, Lead::Perpendicular { length: 5.0 }, 0.0, true, comp);
        let t = contour_open_run(&north_edge, &p, &sec).expect("part open run with comp");
        assert_eq!(t.comps.len(), 2);
        assert!(t.comps.iter().all(|c| c.is_sane(&t.moves) && c.side == CompSide::Left));

        // Open run in air with no part beside it must refuse comp.
        let err = contour_open_run(&north_edge, &p, &empty).expect_err("air centerline refuses comp").to_string();
        assert!(err.contains("needs part material beside the open run"), "{err}");

        // Stock open run (Outside and Inside).
        let t_out = contour_open_run_sided(&north_edge, &p, Side::Outside, &sec, &empty).expect("stock outside");
        assert_eq!(t_out.comps.len(), 2);
        let t_in = contour_open_run_sided(&north_edge, &p, Side::Inside, &sec, &empty).expect("stock inside");
        assert_eq!(t_in.comps.len(), 2);
    }
}

#[test]
fn centerline_and_invalid_leads_or_tight_open_corners_are_refused_by_name() {
    let source = [pt(0.0, 0.0), pt(40.0, 0.0)];
    let ride = offset_climb(&source, 3.0, true);
    let wall = open_wall_at_leave(&source, 0.0, true).unwrap();

    // Un-sided centerline refuses both Wear and Control.
    for comp in [Compensation::Wear, Compensation::Control] {
        let p = base_params(6.0, Lead::Perpendicular { length: 5.0 }, 0.0, true, comp);
        let err = contour_along_chain(&source, &p).expect_err("centerline refused").to_string();
        assert!(err.contains("needs a sided open chain"), "{err}");
    }

    // Invalid lead shapes & short extensions.
    let bad_cases = [
        (Lead::None, 0.0, "no lead-in"),
        (Lead::Linear { length: 2.0 }, 0.0, "at least the tool radius"),
        (Lead::Perpendicular { length: 2.0 }, 0.0, "at least the tool radius"),
        (Lead::Arc { radius: 4.0 }, 0.0, "an arc lead-in alone cannot carry G41/G42"),
        (Lead::Arc { radius: 4.0 }, 2.0, "straight lead-in extension of at least the tool radius"),
        (Lead::Tangential { radius: 1.0 }, 4.0, "tangential lead-in diameter"),
    ];
    for (lead, ext, expect) in bad_cases {
        let p = base_params(6.0, lead, ext, true, Compensation::Wear);
        let err = contour_along_sided_chain(&ride, None, &p).expect_err("bad lead").to_string();
        assert!(err.contains(expect), "{lead:?} ext={ext}: {err}");
    }
    // Linear lead >= r works on an open contour (extends past the open ends in air).
    let p_lin = base_params(6.0, Lead::Linear { length: 5.0 }, 0.0, true, Compensation::Control);
    let t_lin = contour_along_sided_chain(&ride, Some(&wall), &p_lin).expect("linear open lead");
    assert_eq!(t_lin.comps.len(), 2);
    assert!(t_lin.comps.iter().all(|c| c.is_sane(&t_lin.moves) && !c.wear));

    // KeepDown / Ramp / Helix / blend_turns / overlap refused.
    let mut p = base_params(6.0, Lead::Perpendicular { length: 5.0 }, 0.0, true, Compensation::Wear);
    p.links.level = Link::KeepDown;
    assert!(contour_along_sided_chain(&ride, None, &p).unwrap_err().to_string().contains("Clearance or Retract"));

    let mut p = base_params(6.0, Lead::Perpendicular { length: 5.0 }, 0.0, true, Compensation::Wear);
    p.entry = Entry3D::Ramp;
    assert!(contour_along_sided_chain(&ride, None, &p).unwrap_err().to_string().contains("Ramp entry"));

    // Control mode refuses a tight inside corner (U-slot narrower than tool diameter).
    let tight_wall = [pt(20.0, 5.0), pt(0.0, 5.0), pt(0.0, 0.0), pt(20.0, 0.0)];
    let p_ctrl = base_params(6.0, Lead::Perpendicular { length: 5.0 }, 0.0, true, Compensation::Control);
    // Construct a dummy ride that won't fold for a 6 mm tool only if offset is tested against tight wall directly:
    let err = contour_along_sided_chain(&ride, Some(&tight_wall), &p_ctrl).expect_err("tight inside corner").to_string();
    assert!(err.contains("cannot cut the inside corner") && err.contains("Compensation: In computer"), "{err}");

    // Stock to leave on open wall shifts programmed contour by leave, not radius.
    let mut p_leave = base_params(6.0, Lead::Perpendicular { length: 5.0 }, 0.0, true, Compensation::Control);
    p_leave.stock_to_leave = 0.5;
    let ride_l = offset_climb(&source, 3.5, true);
    let wall_l = open_wall_at_leave(&source, 0.5, true).unwrap();
    let t_leave = contour_along_sided_chain(&ride_l, Some(&wall_l), &p_leave).expect("control with leave");
    assert!((t_leave.comps[0].programmed[1].from.y - 0.5).abs() < 1e-3);
    assert!((t_leave.comps[0].radius - 3.0).abs() < 1e-9);
    let _ = wall;
}

/// #7434: a negative stock to leave programs the open wall on the material
/// side of the chain (an undersize wall), in the order of the 0 mm wall;
/// the control still adds the whole radius. Minus the radius is refused.
#[test]
fn a_negative_leave_programs_the_open_wall_past_the_chain() {
    let source = [pt(0.0, 0.0), pt(40.0, 0.0)];
    let run = |w: &[Point2]| w[w.len() - 1].x - w[0].x;
    for (tool_left, side) in [(true, -1.0), (false, 1.0)] {
        let zero = open_wall_at_leave(&source, 0.0, tool_left).unwrap();
        let under = open_wall_at_leave(&source, -0.2, tool_left).unwrap();
        assert!(under.iter().all(|q| (q.y - side * 0.2).abs() < 1e-6), "tool left {tool_left}: {under:?}");
        assert!(run(&zero) * run(&under) > 0.0, "tool left {tool_left}: the wall keeps its order: {zero:?} {under:?}");
    }
    let wall = open_wall_at_leave(&source, -0.2, true).unwrap();
    let mut p = base_params(6.0, Lead::Perpendicular { length: 5.0 }, 0.0, true, Compensation::Control);
    p.stock_to_leave = -0.2;
    let ride = offset_climb(&source, 2.8, true);
    let t = contour_along_sided_chain(&ride, Some(&wall), &p).expect("control with an undersize wall");
    assert!((t.comps[0].programmed[1].from.y + 0.2).abs() < 1e-3, "{:?}", t.comps[0].programmed);
    assert!((t.comps[0].radius - 3.0).abs() < 1e-9);

    p.stock_to_leave = -3.0;
    let err = contour_along_sided_chain(&ride, Some(&wall), &p).expect_err("minus the radius").to_string();
    assert!(err.contains("stock_to_leave -3 mm is as deep as the tool radius 3 mm"), "{err}");
}
