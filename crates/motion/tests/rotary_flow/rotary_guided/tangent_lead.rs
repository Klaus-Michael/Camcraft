//! #6762 part 2: the tangential lead-in and lead-out of Rotary Guided,
//! on the shared lead of #6770. On the plain cylinder (passes ride the
//! ball-centre radius 12) every pass a Lift hop joins enters along a
//! half circle that meets it moving along it, and leaves along the
//! mirrored one: no move lands on or leaves the finished surface along
//! the radial, and the tool holds one pose through each lead. A lead
//! that does not fit under the hop, or whose tool column (the ball, the
//! shank, the holder) meets a face that overhangs it, is not written: the pass keeps its plunge or its
//! lift and the notes name it. A spiral end link that stays in the cut
//! takes no lead. The lead off is the program the kernel rode before
//! (the `one_way` digests pin it bit for bit).
//!
//! Gate map: covers camcraft_motion::multiaxis (rotary_guided,
//! rotary_guided_link, rotary_lead, rotary_lead_drive,
//! rotary_flow_emit's lead) on this suite's own parts.
//!
//! Provenance: our own fixtures; no vendor material consulted.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::multiaxis::{AxisControl, RotaryGuidedLinks, RotaryLead, rotary_guided_avoiding};
use camcraft_motion::tools::Tool;
use camcraft_motion::verify::AVOID_VERIFY_TOL;

use super::parts::*;

/// The ball radius of the suite's 4 mm ball.
const R: f64 = 2.0;
/// The ball-centre radius the passes ride on the radius-10 cylinder.
const SKIN: f64 = 12.0;

/// The program on `facets` with `lead`, `links`, the clearance (the
/// hop) at `clear`, and the axial window `[0, 40]`, gouge-checked.
fn guided(facets: &[Triangle], guide: Vec<Point3>, lead: RotaryLead, links: RotaryGuidedLinks, clear: f64) -> Result<Toolpath, String> {
    guided_with(&ball(2.0 * R), facets, guide, lead, (links, clear))
}

/// [`guided`] with `tool`.
fn guided_with(tool: &Tool, facets: &[Triangle], guide: Vec<Point3>, lead: RotaryLead, (links, clear): (RotaryGuidedLinks, f64)) -> Result<Toolpath, String> {
    let mut p = params(tool, Some(3.0));
    (p.pass_lead, p.links, p.clearance, p.window) = (lead, links, clear, Some((0.0, 40.0)));
    let path = plan(&[guide], facets, &p).map_err(|e| e.to_string())?;
    no_gouge(&path, facets, R);
    no_swept_gouge(&path, facets, R);
    Ok(path)
}

fn straight() -> Vec<Point3> {
    curve(SKIN, |_| 0.0, 0.0, 40.0, 40)
}

fn centres(path: &Toolpath) -> Vec<Point3> {
    path.moves.iter().map(|m| center_of(m, R).expect("every move states its pose")).collect()
}

/// On the finished surface: the push-out keeps the ball radius plus the
/// chord margin, so the passes ride a hair over R 12.
fn on_skin(q: Point3) -> bool {
    cyl(q).1 < SKIN + 0.02
}

/// The radial part of the travel `a -> b`, read at the skin end `at`.
fn radial_part(a: Point3, b: Point3, at: Point3) -> f64 {
    let d = b - a;
    let l = d.dot(d).sqrt();
    let (th, _) = cyl(at);
    (d.x * th.cos() + d.y * th.sin()).abs() / l
}

/// Counts the leads of `on`: every plunge lands `2 * radius` off the
/// skin; every move that lands on the skin from off it, or leaves it,
/// runs along it (no radial plunge or lift on the finished surface);
/// each lead-in holds one pose from its plunge to the pass.
fn assert_tangent_leads(on: &Toolpath, radius: f64) -> usize {
    let c = centres(on);
    let mut leads = 0;
    for i in 1..c.len() {
        let (a, b) = (c[i - 1], c[i]);
        if on.moves[i].kind == MoveKind::Plunge {
            let rise = cyl(b).1 - SKIN;
            assert!((rise - 2.0 * radius).abs() < 0.05, "move {i}: a plunge lands {rise:.3} mm off the skin, not 2r");
            let join = (i..c.len()).find(|&j| on_skin(c[j])).expect("the lead reaches the pass");
            assert!(join - i >= 4, "move {i}: the lead is a chorded half circle");
            let pose = on.moves[i].axis;
            assert!((i..=join).all(|j| on.moves[j].axis == pose), "move {i}: the pose turns during the lead-in");
            leads += 1;
        }
        if on_skin(a) != on_skin(b) {
            let at = if on_skin(a) { a } else { b };
            let k = radial_part(a, b, at);
            assert!(k < 0.3, "move {i} meets the skin {k:.3} along the radial: {:?}", on.moves[i].kind);
        }
    }
    leads
}

#[test]
fn every_lift_join_takes_a_tangent_lead_and_no_plunge_or_lift_touches_the_skin() {
    for (links, guide) in [
        (RotaryGuidedLinks::OneWay, straight()),
        // A twisting guide, both ways: the circle lies in the twisted
        // travel's plane and the pose is still the join's.
        (RotaryGuidedLinks::BothWays, helix(SKIN, 80.0, 0.0, 40.0)),
    ] {
        let off = guided(&cylinder(), guide.clone(), RotaryLead::None, links, 16.0).unwrap();
        let on = guided(&cylinder(), guide, RotaryLead::Tangential { radius: 1.5 }, links, 16.0).unwrap();
        let passes = off.moves.iter().filter(|m| m.kind == MoveKind::Plunge).count();
        assert!(passes >= 10, "{links:?}: a pass family, got {passes}");
        assert_eq!(assert_tangent_leads(&on, 1.5), passes, "{links:?}: every pass takes a lead-in");
        let want = format!("{passes} lead-ins and {passes} lead-outs written");
        assert!(on.notes.iter().any(|n| n.contains(&want)), "{links:?}: no note says {want:?}: {:?}", on.notes);
        assert!(!off.notes.iter().any(|n| n.contains("lead-")), "{links:?}: the lead off says nothing: {:?}", off.notes);
    }
}

#[test]
fn a_radius_that_does_not_fit_under_the_hop_keeps_every_plunge_and_lift_and_says_so() {
    let off = guided(&cylinder(), straight(), RotaryLead::None, RotaryGuidedLinks::BothWays, 16.0).unwrap();
    // A 2.5 mm half circle rises 5 mm off the skin at R 12, to R 17,
    // over the hop cylinder at R 16.
    let on = guided(&cylinder(), straight(), RotaryLead::Tangential { radius: 2.5 }, RotaryGuidedLinks::BothWays, 16.0).unwrap();
    assert_eq!(on.moves, off.moves, "every pass keeps today's plunge and lift");
    let n = off.moves.iter().filter(|m| m.kind == MoveKind::Plunge).count();
    for want in [
        "Rotary Guided: pass 1 keeps its plunge".to_string(),
        format!("pass {n} keeps its lift"),
        "does not fit under the hop".into(),
        "0 lead-ins and 0 lead-outs written".into(),
    ] {
        assert!(on.notes.iter().any(|n| n.contains(&want)), "no note says {want:?}: {:?}", on.notes);
    }
}

/// An open tube of radius `rho` from station `v0` to `v1` about world Z.
fn tube(rho: f64, v0: f64, v1: f64) -> Vec<Triangle> {
    let n = 64;
    (0..n)
        .flat_map(|j| {
            let (a, b) = (TAU * j as f64 / n as f64, TAU * (j + 1) as f64 / n as f64);
            let (p, q, r, s) = (gp(rho, a, v0), gp(rho, b, v0), gp(rho, b, v1), gp(rho, a, v1));
            [Triangle::new(p, q, r), Triangle::new(p, r, s)]
        })
        .collect()
}

#[test]
fn a_face_over_the_lead_that_only_the_shank_meets_keeps_the_plunge_and_names_the_pass() {
    // Two flanges at R 19, 2.2 to 3 mm past each end of the cut: the
    // 2 mm ball on a 1.5 mm lead (at most R 15, 1.5 mm past the end)
    // stays 4 mm clear of them, the radial plunge and lift at the end
    // stand 2.2 mm off them - but the shank over the lead's far side
    // runs through them.
    let mut facets = cylinder();
    facets.extend(tube(19.0, -3.0, -2.2));
    facets.extend(tube(19.0, 42.2, 43.0));
    let off = guided(&facets, straight(), RotaryLead::None, RotaryGuidedLinks::OneWay, 22.0).unwrap();
    let on = guided(&facets, straight(), RotaryLead::Tangential { radius: 1.5 }, RotaryGuidedLinks::OneWay, 22.0).unwrap();
    assert_eq!(on.moves, off.moves, "no lead under a flange is written");
    for want in ["pass 1 keeps its plunge", "the tool above it", "a face overhangs the lead", "0 lead-ins and 0 lead-outs written"] {
        assert!(on.notes.iter().any(|n| n.contains(want)), "no note says {want:?}: {:?}", on.notes);
    }
    // Without the flanges the same leads are written.
    let clear = guided(&cylinder(), straight(), RotaryLead::Tangential { radius: 1.5 }, RotaryGuidedLinks::OneWay, 22.0).unwrap();
    assert!(assert_tangent_leads(&clear, 1.5) >= 10, "{:?}", clear.notes);
}

#[test]
fn a_spiral_end_link_that_stays_in_the_cut_takes_no_lead() {
    let on = guided(&cylinder(), straight(), RotaryLead::Tangential { radius: 1.5 }, RotaryGuidedLinks::Spiral, 16.0).unwrap();
    let notes = on.notes.join("\n");
    let (ramps, ends) = notes
        .split("spiral links - ")
        .nth(1)
        .and_then(|t| {
            let mut w = t.split(' ');
            Some((w.next()?.parse::<usize>().ok()?, w.nth(1)?.parse::<usize>().ok()?))
        })
        .unwrap_or_else(|| panic!("the spiral note: {notes}"));
    assert_eq!(ramps, ends, "every end link stays in the cut on the cylinder: {notes}");
    // One lead-in onto the first pass, one lead-out off the last.
    assert_eq!(assert_tangent_leads(&on, 1.5), 1, "{notes}");
    assert!(notes.contains("1 lead-ins and 1 lead-outs written"), "{notes}");
}

#[test]
fn the_door_refuses_a_lead_radius_by_name() {
    for bad in [0.0, -2.0, f64::NAN, f64::INFINITY] {
        let e = guided(&cylinder(), straight(), RotaryLead::Tangential { radius: bad }, RotaryGuidedLinks::OneWay, 16.0).unwrap_err();
        assert!(e.contains("Rotary Guided") && e.contains("tangential lead radius"), "{bad}: {e}");
    }
}

#[test]
fn a_shank_or_holder_wider_than_the_ball_reads_its_own_radius_over_the_lead() {
    // Flanges at R 19, 4.3 to 5.8 mm past each end of the cut: 2.8 mm
    // from the column over the lead's far side - clear of a 2 mm ball,
    // inside a 4 mm radius - and 4.3 mm from the radial plunge and lift.
    let mut facets = cylinder();
    facets.extend(tube(19.0, -5.8, -4.3));
    facets.extend(tube(19.0, 44.3, 45.8));
    let lead = RotaryLead::Tangential { radius: 1.5 };
    let links = (RotaryGuidedLinks::OneWay, 22.0);
    // A 4 mm ball on an 8 mm shank above a 3 mm flute; then the same
    // ball on its own 4 mm shank, 3 mm long, into an 8 mm holder.
    let mut wide = ball(2.0 * R);
    (wide.flute_len, wide.shank_d) = (3.0, 8.0);
    let mut held = ball(2.0 * R);
    (held.flute_len, held.shank_len, held.holder_d) = (3.0, 3.0, 8.0);
    for (tool, part) in [(wide, "shank"), (held, "holder")] {
        let off = guided_with(&tool, &facets, straight(), RotaryLead::None, links).unwrap();
        let on = guided_with(&tool, &facets, straight(), lead, links).unwrap();
        assert_eq!(on.moves, off.moves, "{part}: no lead under a flange the {part} meets is written");
        let above = format!("the {part} above it");
        for want in ["pass 1 keeps its plunge", above.as_str(), "inside its 4.000 mm radius", "0 lead-ins and 0 lead-outs written"] {
            assert!(on.notes.iter().any(|n| n.contains(want)), "{part}: no note says {want:?}: {:?}", on.notes);
        }
    }
    // The same flanges stand clear of a tool no wider than the ball.
    let slim = guided(&facets, straight(), lead, RotaryGuidedLinks::OneWay, 22.0).unwrap();
    assert!(assert_tangent_leads(&slim, 1.5) >= 10, "{:?}", slim.notes);
}

/// The pass numbers the notes name for `what` ("plunge" or "lift").
fn named(path: &Toolpath, what: &str) -> Vec<usize> {
    let key = format!(" keeps its {what}");
    let mut out: Vec<usize> = path
        .notes
        .iter()
        .filter_map(|n| n.split(&key).next().filter(|h| h.len() < n.len())?.rsplit("pass ").next()?.parse().ok())
        .collect();
    out.sort_unstable();
    out
}

#[test]
fn a_pass_split_by_air_takes_its_leads_at_the_gap_and_the_notes_name_its_own_number() {
    // The parted bar: two radius-10 bodies with a 9 mm air gap between
    // stations 15.5 and 24.5, so every pass splits in two stretches.
    let mut parted = body(|_, _| 10.0, 0.0, 15.5, 5, 64);
    parted.extend(body(|_, _| 10.0, 24.5, 40.0, 5, 64));
    let off = guided(&parted, straight(), RotaryLead::None, RotaryGuidedLinks::OneWay, 16.0).unwrap();
    let plunges = off.moves.iter().filter(|m| m.kind == MoveKind::Plunge).count();
    assert!(plunges >= 20 && plunges % 2 == 0, "every pass splits at the gap: {plunges} plunges");
    let passes = plunges / 2;
    // Fits: leads are written at the gap too - more lead-ins than the
    // passes' first stretches take - and every one left out names its
    // own pass (the ball rolls over a gap edge, where a lead can fail).
    let on = guided(&parted, straight(), RotaryLead::Tangential { radius: 1.5 }, RotaryGuidedLinks::OneWay, 16.0).unwrap();
    let notes = on.notes.join("\n");
    let ins = notes
        .split("tangential leads of 1.500 mm radius - ")
        .nth(1)
        .and_then(|t| t.split(' ').next()?.parse::<usize>().ok())
        .unwrap_or_else(|| panic!("the lead count: {notes}"));
    assert!(ins > passes, "lead-ins onto the stretches after the gap: {ins} for {passes} passes: {notes}");
    assert!(named(&on, "plunge").iter().chain(&named(&on, "lift")).all(|&k| (1..=passes).contains(&k)), "{notes}");
    // Does not fit anywhere (a 4 mm half circle rises 8 mm, over the hop
    // even from the rolled gap edge): each pass's two plunges and two
    // lifts are named by the pass's own number, never the next one's.
    let tight = guided(&parted, straight(), RotaryLead::Tangential { radius: 4.0 }, RotaryGuidedLinks::OneWay, 16.0).unwrap();
    let twice: Vec<usize> = (1..=passes).flat_map(|k| [k, k]).collect();
    assert_eq!(named(&tight, "plunge"), twice, "the plunges name their own pass: {:?}", tight.notes);
    assert_eq!(named(&tight, "lift"), twice, "the lifts name their own pass: {:?}", tight.notes);
}

#[test]
fn a_tangent_lead_inside_a_keep_out_keeps_the_plunge_and_lift_and_clears_it() {
    // A flute-level 'Do not touch' plate stops the pass short of it so the
    // straight plunge and lift stand clear under `hop`, while a 2 mm half
    // circle reaches into its clearance: those leads are refused and the
    // pass keeps its plunge/lift while passes clear of the plate keep leads.
    let tool = ball(6.0);
    let sp = super::avoid::spec_at(vec![("flute plate", super::avoid::plate(17.0))], 0.5);
    let mut p = params(&tool, Some(2.0));
    (p.clearance, p.window) = (30.0, Some((0.0, 40.0)));
    for guide in [curve(10.0, |_| 0.0, 0.0, 40.0, 40), helix(10.0, 80.0, 0.0, 40.0)] {
        let guides = [guide];
        p.pass_lead = RotaryLead::None;
        let off = rotary_guided_avoiding(&guides, (&cylinder(), &stated_axis()), &p, (&AxisControl::default(), Some(&sp)))
            .expect("the lead-off kept program");
        assert!(sp.hits_named(&off, AVOID_VERIFY_TOL).expect("swept").is_empty());
        p.pass_lead = RotaryLead::Tangential { radius: 2.0 };
        let on = rotary_guided_avoiding(&guides, (&cylinder(), &stated_axis()), &p, (&AxisControl::default(), Some(&sp)))
            .expect("the lead-on kept program");
        let hits = sp.hits_named(&on, AVOID_VERIFY_TOL).expect("the swept check runs");
        assert!(hits.is_empty(), "the tangential leads must respect 'Do not touch': {hits:?}");
        let notes = on.notes.join("\n");
        assert!(notes.contains("keeps its plunge") && notes.contains("keeps its lift"), "{notes}");
        assert!(notes.contains("Do not touch"), "{notes}");
        let ins = notes
            .split("tangential leads of 2.000 mm radius - ")
            .nth(1)
            .and_then(|t| t.split(' ').next()?.parse::<usize>().ok())
            .unwrap_or_else(|| panic!("the lead count: {notes}"));
        assert!(ins > 0, "passes away from the plate still take leads: {notes}");
    }
}

#[test]
fn a_lift_inside_a_keep_out_with_a_tangent_lead_is_still_refused_by_name() {
    let tool = ball(6.0);
    let sp = super::avoid::spec_at(vec![("patch", super::avoid::patch(TAU * 4.0 / 64.0))], 3.0);
    let mut p = params(&tool, Some(2.0));
    (p.clearance, p.pass_lead) = (16.0, RotaryLead::Tangential { radius: 1.5 });
    let why = rotary_guided_avoiding(&[straight()], (&cylinder(), &stated_axis()), &p, (&AxisControl::default(), Some(&sp)))
        .expect_err("a Lift link inside the clearance must still be refused")
        .to_string();
    assert!(why.contains("a link between passes comes within the 3.000 mm clearance of 'Do not touch' patch"), "{why}");
    assert!(why.contains("raise the retract"), "{why}");
}

#[test]
fn a_tangent_lead_with_stock_to_leave_keeps_the_allowance_and_lays_down() {
    let tool = ball(4.0);
    let mut p = params(&tool, Some(2.0));
    (p.pass_lead, p.clearance, p.window) = (RotaryLead::Tangential { radius: 1.5 }, 18.0, Some((0.0, 40.0)));
    let (s, guide) = (0.4, [helix(10.0, 80.0, 0.0, 40.0)]);
    let path = camcraft_motion::multiaxis::rotary_guided_leave(&guide, &cylinder(), &stated_axis(), &p, &AxisControl::default(), s)
        .expect("leave with tangential lead plans");
    let gaps = crate::leave::centre_gaps(&path, &cylinder(), 2.0);
    let low = gaps.iter().copied().fold(f64::INFINITY, f64::min);
    assert!(low >= 2.0 + s - 1e-6, "laid down ball comes {:.6} mm off the cylinder", low - 2.0);
    assert!(path.notes.iter().any(|n| n.contains("lead-ins and")), "{:?}", path.notes);
}
