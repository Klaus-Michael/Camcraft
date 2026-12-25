//! The posed lead hook's own pins (#7479 slice A), on a hand-built posed
//! pass: a cut along the axis at ball-centre radius 4 over a floor at
//! radius 3, entered by a radial plunge from the radius-7 cylinder and
//! left by a radial retract onto it.
//! - Off is the path untouched.
//! - A lead that fits is written, tangent at both joins, under one pose.
//! - A radius over the cylinder is left out with a note.
//! - A lead that would gouge is left out with a note.
//! - A plunge off the radial takes no lead.

use super::*;

const R: f64 = 1.0;
const POSE: [f64; 3] = [0.0, 0.0, 1.0];

fn p3(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

/// The test tool: a 1 mm ball on 2 mm of flute, a 1.5 mm shank (wider
/// than the ball, as on the catalog's small balls) 30 mm long, and a
/// 10 mm holder above it.
fn cutter() -> Cutter {
    Cutter { radius: 1.0, corner_r: 1.0, tip_angle: 0.0, flute_len: 2.0, shank_radius: 1.5, shank_len: 30.0, holder_radius: 10.0, holder_len: 40.0, body: None, neck: None, undercut: None, pilot: None, outline: None }
}

fn axis() -> Axis {
    Axis { origin: p3(0.0, 0.0, 0.0), dir: p3(1.0, 0.0, 0.0) }
}

/// The floor the pass rides: a big triangle in the plane z = 3.
fn floor() -> Vec<Triangle> {
    vec![Triangle::new(p3(-50.0, -50.0, 3.0), p3(50.0, -50.0, 3.0), p3(0.0, 50.0, 3.0))]
}

/// A posed move to the ball centre `c`, its tip one ball radius under.
fn mv(kind: MoveKind, from: Point3, c: Point3, feed: Option<f64>) -> Move {
    Move { axis: Some(POSE), ..Move::new(kind, from, tip(c, POSE, R), feed) }
}

/// Open over x = `x0` (centre radius 7), plunge to radius 4 there, cut
/// along +x to x = 15, retract radially to 7, and index on the cylinder.
fn pass(x0: f64) -> Toolpath {
    let c = |x: f64, z: f64| p3(x, 0.0, z);
    let mut ms = vec![mv(MoveKind::Rapid, tip(c(x0, 7.0), POSE, R), c(x0, 7.0), None)];
    let mut at = |kind, to: Point3, feed| {
        let from = ms.last().map_or(to, |m: &Move| m.to);
        ms.push(mv(kind, from, to, feed));
    };
    at(MoveKind::Plunge, c(5.0, 4.0), Some(200.0));
    for x in [8.0, 11.0, 15.0] {
        at(MoveKind::Feed, c(x, 4.0), Some(800.0));
    }
    at(MoveKind::Feed, c(15.0, 7.0), Some(800.0));
    at(MoveKind::Rapid, p3(15.0, 7.0 * 0.3f64.sin(), 7.0 * 0.3f64.cos()), None);
    Toolpath::new(ms)
}

fn lead(radius: f64) -> RotaryLead {
    RotaryLead::Tangential { radius }
}

fn run(path: Toolpath, facets: &[Triangle], radius: f64) -> Toolpath {
    rotary_lead_posed(path, facets, &axis(), (R, 0.0, &cutter()), lead(radius), 0.01, "Rotary Parallel").unwrap()
}

fn unit(a: Point3) -> Point3 {
    scale(a, 1.0 / a.dot(a).sqrt())
}

#[test]
fn off_is_the_path_untouched() {
    let p = pass(5.0);
    let got = rotary_lead_posed(p.clone(), &floor(), &axis(), (R, 0.0, &cutter()), RotaryLead::None, 0.01, "Rotary Parallel").unwrap();
    assert_eq!(got, p, "the lead off must hand the path back bit for bit, notes included");
}

#[test]
fn a_lead_that_fits_replaces_the_plunge_and_the_lift() {
    let got = run(pass(5.0), &floor(), 1.0);
    assert!(
        got.notes.iter().any(|n| n.contains("1 lead-ins and 1 lead-outs written")),
        "{:?}",
        got.notes
    );
    assert!(!got.notes.iter().any(|n| n.contains("keeps its")), "{:?}", got.notes);
    // The plunge stops 2r off the pass start, on its radial: never on the skin.
    let plunge = got.moves.iter().position(|m| m.kind == MoveKind::Plunge).unwrap();
    let top = centre(&got.moves[plunge], R);
    assert!((top - p3(5.0, 0.0, 6.0)).dot(top - p3(5.0, 0.0, 6.0)).sqrt() < 1e-12, "{top:?}");
    // The lead's chords hold the pass's pose, and the last one meets the
    // pass start moving along the pass.
    let first_cut = got.moves.iter().position(|m| centre(m, R) == p3(8.0, 0.0, 4.0)).unwrap();
    let lead_in = &got.moves[plunge..first_cut];
    assert!(lead_in.iter().all(|m| m.axis == Some(POSE)), "the rotary turned during the lead-in");
    let join = &got.moves[first_cut - 1];
    assert_eq!(centre(join, R), p3(5.0, 0.0, 4.0), "the lead-in ends on the pass start");
    let into = unit(join.to - join.from);
    assert!(into.dot(p3(1.0, 0.0, 0.0)) > 0.98, "the lead-in meets the pass at {into:?}");
    assert_eq!(got.moves[first_cut].from, join.to, "the cut chains on the lead");
    // The lead-out leaves the pass end along the pass and climbs 2r.
    let end = got.moves.iter().position(|m| centre(m, R) == p3(15.0, 0.0, 4.0)).unwrap();
    let out = unit(got.moves[end + 1].to - got.moves[end + 1].from);
    assert!(out.dot(p3(1.0, 0.0, 0.0)) > 0.98, "the lead-out leaves the pass at {out:?}");
    let retract = got.moves.iter().position(|m| centre(m, R) == p3(15.0, 0.0, 7.0)).unwrap();
    let rise = centre(&got.moves[retract - 1], R);
    assert!((rise - p3(15.0, 0.0, 6.0)).dot(rise - p3(15.0, 0.0, 6.0)).sqrt() < 1e-12, "{rise:?}");
    assert!(got.moves.windows(2).all(|w| w[1].from == w[0].to), "the path broke its chain");
}

#[test]
fn a_radius_over_the_cylinder_is_left_out_with_a_note() {
    let p = pass(5.0);
    // 2 * 2 off a radius-4 centre stands at 8, over the radius-7 cylinder.
    let got = run(p.clone(), &floor(), 2.0);
    assert_eq!(got.moves, p.moves, "a lead that does not fit keeps today's plunge and lift");
    for end in ["in", "out"] {
        assert!(
            got.notes.iter().any(|n| n.contains("keeps its") && n.contains(&format!("lead-{end} is not written")) && n.contains("does not fit")),
            "{:?}",
            got.notes
        );
    }
    assert!(got.notes.iter().any(|n| n.contains("0 lead-ins and 0 lead-outs written")), "{:?}", got.notes);
}

#[test]
fn a_lead_that_would_gouge_is_left_out_with_a_note() {
    // A wall at x = 3.5: the plunge at x = 5 clears it by 1.5, but the
    // lead-in circle swings back to x = 4, half a ball radius off it.
    let mut facets = floor();
    facets.push(Triangle::new(p3(3.5, -20.0, 3.0), p3(3.5, 20.0, 3.0), p3(3.5, 0.0, 9.0)));
    let p = pass(5.0);
    let got = run(p.clone(), &facets, 1.0);
    assert!(
        got.notes.iter().any(|n| n.contains("pass 1 keeps its plunge") && n.contains("would gouge")),
        "{:?}",
        got.notes
    );
    assert!(got.notes.iter().any(|n| n.contains("0 lead-ins and 1 lead-outs written")), "{:?}", got.notes);
    assert_eq!(got.moves[..3], p.moves[..3], "the refused lead-in keeps today's opening and plunge");
}

#[test]
fn a_lead_out_that_would_gouge_is_left_out_with_a_note() {
    // A wall at x = 16.5: the pass end at x = 15 and its lift clear it by
    // 1.5, but the lead-out circle swings on to x = 16, half a ball
    // radius off it.
    let mut facets = floor();
    facets.push(Triangle::new(p3(16.5, -20.0, 3.0), p3(16.5, 20.0, 3.0), p3(16.5, 0.0, 9.0)));
    let p = pass(5.0);
    let got = run(p.clone(), &facets, 1.0);
    assert!(
        got.notes.iter().any(|n| n.contains("pass 1 keeps its lift") && n.contains("would gouge")),
        "{:?}",
        got.notes
    );
    assert!(got.notes.iter().any(|n| n.contains("1 lead-ins and 0 lead-outs written")), "{:?}", got.notes);
    let n = p.moves.len();
    assert_eq!(got.moves[got.moves.len() - 3..], p.moves[n - 3..], "the refused lead-out keeps today's pass end and lift");
}

/// A roof plate at z = 6.8 over x in [0, 2.8] (the pre-review's probe B,
/// its edge set between the ball and the shank): over the back of the
/// lead-in circle (centre x = 4, z = 5) its edge stands 1.2 off the
/// tool's column - outside the 1 mm ball, inside the 1.5 mm shank, which
/// stands from z = 6 up. The ball clears it everywhere on the circle,
/// and the plunge at x = 5 clears it by 2.2, shank and all.
fn roofed() -> Vec<Triangle> {
    let mut facets = floor();
    facets.push(Triangle::new(p3(0.0, -3.0, 6.8), p3(2.8, -3.0, 6.8), p3(2.8, 3.0, 6.8)));
    facets.push(Triangle::new(p3(0.0, -3.0, 6.8), p3(2.8, 3.0, 6.8), p3(0.0, 3.0, 6.8)));
    facets
}

#[test]
fn a_lead_under_an_overhang_keeps_its_plunge_with_a_note() {
    let p = pass(5.0);
    let got = run(p.clone(), &roofed(), 1.0);
    assert!(
        got.notes.iter().any(|n| n.contains("pass 1 keeps its plunge") && n.contains("tool's shank") && n.contains("overhangs the lead")),
        "{:?}",
        got.notes
    );
    assert!(got.notes.iter().any(|n| n.contains("0 lead-ins and 1 lead-outs written")), "{:?}", got.notes);
    assert_eq!(got.moves[..3], p.moves[..3], "the refused lead-in keeps today's opening and plunge");
}

#[test]
fn the_overhang_is_read_with_the_shank_radius_not_the_ball() {
    // The same roof, a tool whose shank is no wider than its ball: 1.2
    // off the column clears it, and the lead is written. So the refusal
    // above is the 1.5 mm shank's, not the ball's.
    let slim = Cutter { shank_radius: 1.0, ..cutter() };
    let got = rotary_lead_posed(pass(5.0), &roofed(), &axis(), (R, 0.0, &slim), lead(1.0), 0.01, "Rotary Parallel").unwrap();
    assert!(got.notes.iter().any(|n| n.contains("1 lead-ins and 1 lead-outs written")), "{:?}", got.notes);
}

#[test]
fn a_holder_under_an_overhang_keeps_its_plunge_with_a_note() {
    // A plate at z = 40 over x up to -5.5: the 10 mm holder stands from
    // 32 mm above the tip, so over the lead circle's back (x = 4) it
    // passes 9.5 off the plate's edge, while over the plunge at x = 5 it
    // clears it by 10.5. The ball and the shank are far below.
    let mut facets = floor();
    facets.push(Triangle::new(p3(-30.0, -3.0, 40.0), p3(-5.5, -3.0, 40.0), p3(-5.5, 3.0, 40.0)));
    facets.push(Triangle::new(p3(-30.0, -3.0, 40.0), p3(-5.5, 3.0, 40.0), p3(-30.0, 3.0, 40.0)));
    let got = run(pass(5.0), &facets, 1.0);
    assert!(
        got.notes.iter().any(|n| n.contains("pass 1 keeps its plunge") && n.contains("tool's holder")),
        "{:?}",
        got.notes
    );
    assert!(got.notes.iter().any(|n| n.contains("0 lead-ins and 1 lead-outs written")), "{:?}", got.notes);
}

/// A floor at z = 2.5, so the pass (centres at z = 4) leaves 0.5 mm, and
/// a wall at x = 2.8: the plunge at x = 5 clears it by 2.2, and the
/// lead-in circle swings back to x = 4, 1.2 off it - outside the 1 mm
/// ball, inside the 1.5 mm of the ball and the stock to leave.
fn low_floor(wall: bool) -> Vec<Triangle> {
    let mut facets = vec![Triangle::new(p3(-50.0, -50.0, 2.5), p3(50.0, -50.0, 2.5), p3(0.0, 50.0, 2.5))];
    if wall {
        facets.push(Triangle::new(p3(2.8, -20.0, 2.5), p3(2.8, 20.0, 2.5), p3(2.8, 0.0, 9.0)));
    }
    facets
}

/// The lead of radius 1 with `s` mm to leave, on a tool whose shank is no
/// wider than its ball: what refuses here is the ball's own read.
fn left(facets: &[Triangle], s: f64) -> Toolpath {
    let slim = Cutter { shank_radius: 1.0, ..cutter() };
    rotary_lead_posed(pass(5.0), facets, &axis(), (R, s, &slim), lead(1.0), 0.01, "Rotary Parallel").unwrap()
}

#[test]
fn a_lead_inside_the_stock_to_leave_keeps_its_plunge_with_a_note() {
    // #7477: the pass's guards read the ball grown by the stock to leave,
    // and so does the lead. Without an allowance the same lead is written.
    let bare = left(&low_floor(true), 0.0);
    assert!(bare.notes.iter().any(|n| n.contains("1 lead-ins and 1 lead-outs written")), "{:?}", bare.notes);
    let got = left(&low_floor(true), 0.5);
    assert!(
        got.notes.iter().any(|n| n.contains("pass 1 keeps its plunge") && n.contains("grown by the 0.500 mm stock to leave")),
        "{:?}",
        got.notes
    );
    assert!(got.notes.iter().any(|n| n.contains("0 lead-ins and 1 lead-outs written")), "{:?}", got.notes);
    assert_eq!(got.moves[..3], pass(5.0).moves[..3], "the refused lead-in keeps today's opening and plunge");
}

#[test]
fn the_stock_to_leave_does_not_move_a_lead_that_clears_it() {
    let (bare, got) = (left(&low_floor(false), 0.0), left(&low_floor(false), 0.5));
    assert!(got.notes.iter().any(|n| n.contains("1 lead-ins and 1 lead-outs written")), "{:?}", got.notes);
    assert_eq!(got, bare, "the allowance is read by the proofs only: the same moves and notes");
}

#[test]
fn a_stock_to_leave_that_does_not_read_is_refused_by_name() {
    for bad in [-0.5, f64::NAN, f64::INFINITY] {
        let e = rotary_lead_posed(pass(5.0), &floor(), &axis(), (R, bad, &cutter()), lead(1.0), 0.01, "Rotary Parallel").unwrap_err();
        assert!(e.to_string().contains("a stock to leave of 0 or more mm"), "{e}");
    }
}

#[test]
fn a_plunge_off_the_radial_takes_no_lead() {
    // The opening stands over x = 4: the plunge to x = 5 runs slanted.
    let got = run(pass(4.0), &floor(), 1.0);
    assert!(
        got.notes.iter().any(|n| n.contains("keeps its plunge") && n.contains("does not run along the station radial")),
        "{:?}",
        got.notes
    );
}

#[test]
fn a_radius_that_is_not_above_0_is_refused_by_name() {
    for bad in [0.0, -1.0, f64::NAN] {
        let e = rotary_lead_posed(pass(5.0), &floor(), &axis(), (R, 0.0, &cutter()), lead(bad), 0.01, "Rotary Contour").unwrap_err();
        assert!(e.to_string().contains("Rotary Contour: the tangential lead radius"), "{e}");
    }
}

#[test]
fn the_slope_of_a_ring_is_its_tangent_and_of_a_line_its_chord() {
    // Three stations on a ring of radius 4: the slope at the first is
    // square to its radius, where the chord turns half a step inward.
    let on = |th: f64| p3(0.0, 4.0 * th.cos(), 4.0 * th.sin());
    let (a, b, c) = (on(0.0), on(0.2), on(0.4));
    let t = unit(tangent(a, b, Some(c)));
    assert!(t.dot(unit(a)).abs() < 5e-3, "the slope leans {} off the tangent", t.dot(unit(a)));
    assert!(unit(b - a).dot(unit(a)).abs() > 0.09, "the chord itself leans inward");
    // On a straight pass the slope is the chord, and with two stations
    // the chord stands.
    let (a, b, c) = (p3(0.0, 0.0, 4.0), p3(2.0, 0.0, 4.0), p3(5.0, 0.0, 4.0));
    assert!(unit(tangent(a, b, Some(c))).dot(p3(1.0, 0.0, 0.0)) > 1.0 - 1e-12);
    assert_eq!(tangent(a, b, None), b - a);
}

/// The low floor (the pass leaves 0.5 mm) under the roof of `roofed`.
fn low_roofed() -> Vec<Triangle> {
    let mut facets = low_floor(false);
    facets.extend(roofed().into_iter().skip(1));
    facets
}

#[test]
fn a_roof_inside_the_grown_ball_over_a_lead_keeps_its_plunge() {
    // The roof's edge stands 1.2 off the column over the lead-in's back:
    // outside the 1 mm ball and the 1 mm shank, inside the ball grown by
    // 0.5 mm. The swept ball clears it; the ball's column read does not.
    let bare = left(&low_roofed(), 0.0);
    assert!(bare.notes.iter().any(|n| n.contains("1 lead-ins and 1 lead-outs written")), "{:?}", bare.notes);
    let got = left(&low_roofed(), 0.5);
    assert!(
        got.notes.iter().any(|n| n.contains("pass 1 keeps its plunge") && n.contains("tool's ball") && n.contains("grown by the 0.500 mm stock to leave")),
        "{:?}",
        got.notes
    );
    assert!(got.notes.iter().any(|n| n.contains("0 lead-ins and 1 lead-outs written")), "{:?}", got.notes);
}

#[test]
fn a_refusal_the_ball_did_not_make_does_not_name_the_stock_to_leave() {
    // A radius of 2 rises over the cylinder at both ends: the fit refuses
    // it before any ball is read, so the note names no allowance.
    let got = rotary_lead_posed(pass(5.0), &low_floor(false), &axis(), (R, 0.5, &cutter()), lead(2.0), 0.01, "Rotary Parallel").unwrap();
    let fit: Vec<_> = got.notes.iter().filter(|n| n.contains("keeps its") && n.contains("does not fit")).collect();
    assert_eq!(fit.len(), 2, "{:?}", got.notes);
    assert!(fit.iter().all(|n| !n.contains("stock to leave")), "{fit:?}");
}

#[test]
fn a_shank_inside_the_stock_to_leave_over_a_lead_keeps_its_plunge() {
    // A roof at z = 8, over the link cylinder (radius 7) so only the shank
    // reads it, its edge 1.75 off the column over the lead-in's back
    // (x = 4): outside the real 1.5 mm shank, inside the shank grown by
    // 0.5 mm, as the "Do not touch" keep-out grows it (#7477, #7407).
    let mut facets = low_floor(false);
    facets.push(Triangle::new(p3(-3.0, -3.0, 8.0), p3(2.25, -3.0, 8.0), p3(2.25, 3.0, 8.0)));
    facets.push(Triangle::new(p3(-3.0, -3.0, 8.0), p3(2.25, 3.0, 8.0), p3(-3.0, 3.0, 8.0)));
    let at = |s: f64| rotary_lead_posed(pass(5.0), &facets, &axis(), (R, s, &cutter()), lead(1.0), 0.01, "Rotary Parallel").unwrap();
    let bare = at(0.0);
    assert!(bare.notes.iter().any(|n| n.contains("1 lead-ins and 1 lead-outs written")), "{:?}", bare.notes);
    let got = at(0.5);
    assert!(
        got.notes.iter().any(|n| n.contains("pass 1 keeps its plunge")
            && n.contains("tool's shank")
            && n.contains("(the shank read grown by the 0.500 mm stock to leave)")),
        "{:?}",
        got.notes
    );
    assert!(got.notes.iter().any(|n| n.contains("0 lead-ins and 1 lead-outs written")), "{:?}", got.notes);
}

#[test]
fn a_one_move_pass_takes_its_lead_in_along_the_pass_not_toward_its_retract() {
    // Plunge to (5, 4), one cut to (8, 4), a radial feed retract to (8, 7):
    // the retract is a link, so the lead-in's tangent is the cut's chord.
    let c = |x: f64, z: f64| p3(x, 0.0, z);
    let mut ms = vec![mv(MoveKind::Rapid, tip(c(5.0, 7.0), POSE, R), c(5.0, 7.0), None)];
    for (k, to, f) in [(MoveKind::Plunge, c(5.0, 4.0), Some(200.0)), (MoveKind::Feed, c(8.0, 4.0), Some(800.0)), (MoveKind::Feed, c(8.0, 7.0), Some(800.0))] {
        let from = ms.last().map_or(to, |m: &Move| m.to);
        ms.push(mv(k, from, to, f));
    }
    let from = ms.last().map_or(c(0.0, 0.0), |m| m.to);
    ms.push(mv(MoveKind::Rapid, from, p3(8.0, 7.0 * 0.3f64.sin(), 7.0 * 0.3f64.cos()), None));
    let got = run(Toolpath::new(ms), &floor(), 1.0);
    assert!(got.notes.iter().any(|n| n.contains("1 lead-ins and 1 lead-outs written")), "{:?}", got.notes);
    let first_cut = got.moves.iter().position(|m| centre(m, R) == c(8.0, 4.0)).unwrap();
    let join = &got.moves[first_cut - 1];
    assert_eq!(centre(join, R), c(5.0, 4.0), "the lead-in ends on the pass start");
    let into = unit(join.to - join.from);
    assert!(into.dot(p3(1.0, 0.0, 0.0)) > 0.98, "the lead-in meets the one-move pass at {into:?}");
}
