//! #6762: the tangential lead-in and lead-out of Rotary Flow. On the
//! ring band (an open 12-sided prism, two closed rings, the Lift link)
//! each pass enters along a half circle that meets its start in
//! position and direction, and leaves along the mirrored one, the tool
//! holding one pose through each lead. A lead that would gouge, or
//! whose radius does not fit under the hop cylinder, is not written:
//! that pass keeps its plunge or lift and the notes name it. The lead
//! off writes today's program (the Lift digest in `seams` pins it bit
//! for bit).
//!
//! Gate map: covers camcraft_motion::multiaxis (rotary_flow,
//! rotary_lead, rotary_lead_drive, rotary_flow_emit's lead) on this
//! crate's own fixtures.
//!
//! Provenance: our own fixtures; no vendor material consulted.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::multiaxis::{rotary_flow, AxisControl, RotaryLead};

use crate::fixture::*;

const BALL_R: f64 = 1.0;

fn ring_band(lead: RotaryLead, extra: &[Triangle]) -> Result<Toolpath, String> {
    let mut facets = prism(12, R_ROOT, 0.0, 4.0);
    facets.extend_from_slice(extra);
    let chains = vec![ring(12, R_ROOT, 0.0), ring(12, R_ROOT, 4.0)];
    let tool = ball(2.0);
    let mut q = params(&tool, Some(0.9));
    q.pass_lead = lead;
    let path = rotary_flow(&chains, &facets, &stated_axis(), &q, &AxisControl::default()).map_err(|e| e.to_string())?;
    no_gouge(&path, &facets, BALL_R);
    no_swept_gouge(&path, &facets, BALL_R);
    Ok(path)
}

fn centres(path: &Toolpath) -> Vec<Point3> {
    path.moves.iter().map(|m| center_of(m, BALL_R).expect("every move states its pose")).collect()
}

fn unit(a: Point3, b: Point3) -> Point3 {
    let d = b - a;
    let l = d.dot(d).sqrt();
    p3(d.x / l, d.y / l, d.z / l)
}

fn same(a: Point3, b: Point3) -> bool {
    let d = a - b;
    d.dot(d).sqrt() < 1e-9
}

/// The pass starts (plunge landings) and ends (the station before each
/// retract or exit feed) of the lead-off program.
fn joins(off: &Toolpath) -> (Vec<Point3>, Vec<Point3>) {
    let c = centres(off);
    let starts = (0..c.len()).filter(|&i| off.moves[i].kind == MoveKind::Plunge).map(|i| c[i]).collect();
    // A pass ends where the next move leaves along the radial: its
    // centre stands farther from the axis by more than a millimetre.
    let ends = (1..c.len())
        .filter(|&i| off.moves[i - 1].kind == MoveKind::Feed && cyl(c[i]).1 > cyl(c[i - 1]).1 + 1.0)
        .map(|i| c[i - 1])
        .collect();
    (starts, ends)
}

#[test]
fn the_tangential_lead_meets_each_pass_start_and_end_in_position_and_direction() {
    let off = ring_band(RotaryLead::None, &[]).unwrap();
    let on = ring_band(RotaryLead::Tangential { radius: 2.0 }, &[]).unwrap();
    let (starts, ends) = joins(&off);
    assert_eq!(starts.len(), 6, "six passes: {:?}", off.notes);
    let c = centres(&on);
    // The chord half-angle of a 2 mm circle at the 0.01 mm chord budget.
    let bound = (1.0 - 0.01 / 2.0f64).acos() + 1e-9;
    for (k, s) in starts.iter().enumerate() {
        let i = c.iter().position(|q| same(*q, *s)).unwrap_or_else(|| panic!("pass {} start not reached", k + 1));
        assert_eq!(on.moves[i].kind, MoveKind::Feed, "pass {}: the lead arrives at feed, not by a plunge", k + 1);
        let (into, along) = (unit(c[i - 1], c[i]), unit(c[i], c[i + 1]));
        let turn = into.dot(along).clamp(-1.0, 1.0).acos();
        assert!(turn <= bound, "pass {}: the lead-in meets the pass {turn:.4} rad off its tangent", k + 1);
        // The lead holds one pose from its plunge to the join: the
        // rotary axis does not turn during the lead.
        let plunge = (0..i).rev().find(|&j| on.moves[j].kind == MoveKind::Plunge).expect("the lead's plunge");
        assert!(i - plunge >= 4, "pass {}: the lead is a chorded half circle", k + 1);
        let pose = on.moves[i].axis;
        assert!((plunge..=i).all(|j| on.moves[j].axis == pose), "pass {}: the pose turns during the lead-in", k + 1);
        let rise = cyl(c[plunge]).1 - cyl(c[i]).1;
        assert!((rise - 4.0).abs() < 0.2, "pass {}: the lead-in starts {rise:.3} mm out, not 2r", k + 1);
    }
    assert_eq!(ends.len(), 6, "six pass ends");
    for (k, e) in ends.iter().enumerate() {
        let i = c.iter().rposition(|q| same(*q, *e)).unwrap_or_else(|| panic!("pass {} end not reached", k + 1));
        let (into, out) = (unit(c[i - 1], c[i]), unit(c[i], c[i + 1]));
        let turn = into.dot(out).clamp(-1.0, 1.0).acos();
        assert!(turn <= bound, "pass {}: the lead-out leaves the pass {turn:.4} rad off its tangent", k + 1);
        assert_eq!(on.moves[i + 1].axis, on.moves[i].axis, "pass {}: the pose turns into the lead-out", k + 1);
    }
    assert!(
        on.notes.iter().any(|n| n.contains("6 lead-ins and 6 lead-outs written")),
        "the notes count the leads: {:?}",
        on.notes
    );
}

#[test]
fn the_lead_off_writes_the_lift_program_and_no_lead_note() {
    let off = ring_band(RotaryLead::None, &[]).unwrap();
    assert!(!off.notes.iter().any(|n| n.contains("lead")), "{:?}", off.notes);
    let plunges = off.moves.iter().filter(|m| m.kind == MoveKind::Plunge).count();
    assert_eq!(plunges, 6, "the off program plunges onto every pass");
}

#[test]
fn a_radius_that_does_not_fit_under_the_hop_keeps_the_plunge_and_says_so() {
    let off = ring_band(RotaryLead::None, &[]).unwrap();
    // The hop is the clearance cylinder (r14), the passes ride r9: a
    // 3 mm half circle rises 6 mm, to r15.
    let on = ring_band(RotaryLead::Tangential { radius: 3.0 }, &[]).unwrap();
    assert_eq!(on.moves, off.moves, "every pass keeps today's plunge and lift");
    for want in ["pass 1 of band 1 keeps its plunge", "pass 6 of band 1 keeps its lift", "does not fit under the hop"] {
        assert!(on.notes.iter().any(|n| n.contains(want)), "no note says {want:?}: {:?}", on.notes);
    }
    assert!(on.notes.iter().any(|n| n.contains("0 lead-ins and 0 lead-outs written")), "{:?}", on.notes);
}

#[test]
fn a_lead_that_would_gouge_keeps_the_plunge_and_names_the_pass() {
    // The groove: an open helical band, so the ground behind a pass
    // start is beyond the band's end - nothing the passes ride.
    let (facets, chains) = (groove(N_CIRC, TURNS, 0.0), root_pair(N_CIRC, TURNS, 0.0));
    let tool = ball(2.0);
    let mut q = params(&tool, Some(0.9));
    let off = rotary_flow(&chains, &facets, &stated_axis(), &q, &AxisControl::default()).unwrap();
    let c = centres(&off);
    let i = off.moves.iter().position(|m| m.kind == MoveKind::Plunge).unwrap();
    // A fin square to the pass 1.3 mm behind its start: the radial
    // plunge clears it by more than the ball, a 1 mm half circle -
    // reaching 1 mm back - does not.
    let (c0, t) = (c[i], unit(c[i], c[i + 1]));
    let n = unit(p3(0.0, 0.0, c0.z), c0);
    let w = p3(t.y * n.z - t.z * n.y, t.z * n.x - t.x * n.z, t.x * n.y - t.y * n.x);
    let at = |a: f64, b: f64| {
        p3(c0.x - 1.3 * t.x + a * n.x + b * w.x, c0.y - 1.3 * t.y + a * n.y + b * w.y, c0.z - 1.3 * t.z + a * n.z + b * w.z)
    };
    let mut fenced = facets.clone();
    fenced.push(Triangle::new(at(-0.5, -1.5), at(1.5, -1.5), at(1.5, 1.5)));
    fenced.push(Triangle::new(at(-0.5, -1.5), at(1.5, 1.5), at(-0.5, 1.5)));
    q.pass_lead = RotaryLead::Tangential { radius: 1.0 };
    let on = rotary_flow(&chains, &fenced, &stated_axis(), &q, &AxisControl::default()).unwrap();
    no_swept_gouge(&on, &fenced, BALL_R);
    let gouged: Vec<&String> = on.notes.iter().filter(|n| n.contains("lead-in is not written") && n.contains("gouge")).collect();
    assert!(gouged.iter().any(|n| n.contains("pass 1 of band 1 keeps its plunge")), "{:?}", on.notes);
    // Pass 1 keeps today's opening plunge, to the station the off
    // program plunged to.
    let j = on.moves.iter().position(|m| m.kind == MoveKind::Plunge).unwrap();
    assert!(same(centres(&on)[j], c0), "pass 1 does not plunge onto its start");
    // Without the fin the same lead is written.
    let clear = rotary_flow(&chains, &facets, &stated_axis(), &q, &AxisControl::default()).unwrap();
    assert!(!clear.notes.iter().any(|n| n.contains("pass 1 of band 1 keeps its plunge")), "{:?}", clear.notes);
}

#[test]
fn the_door_refuses_a_lead_radius_by_name() {
    for bad in [0.0, -2.0, f64::NAN, f64::INFINITY] {
        let e = ring_band(RotaryLead::Tangential { radius: bad }, &[]).unwrap_err();
        assert!(e.contains("tangential lead radius"), "{bad}: {e}");
    }
}

/// The groove (an open helical band: the ground behind a pass start is
/// beyond the band's end) cut by `tool` with a 1 mm lead, a plate standing
/// 3.5 mm out over the ground `s0` to `s1` mm behind pass 1's start (1 mm
/// either side across the pass). Returns pass 1's start and the lead-on
/// program, which keeps the ball off the plated part (`None`: no plate).
fn plated_groove(tool: &camcraft_motion::tools::Tool, plate: Option<(f64, f64)>) -> (Point3, Toolpath) {
    let (facets, chains) = (groove(N_CIRC, TURNS, 0.0), root_pair(N_CIRC, TURNS, 0.0));
    let mut q = params(tool, Some(0.9));
    // The plate stands out past the 14 mm clearance: the hop clears it.
    q.clearance = 20.0;
    let off = rotary_flow(&chains, &facets, &stated_axis(), &q, &AxisControl::default()).unwrap();
    let c = centres(&off);
    let i = off.moves.iter().position(|m| m.kind == MoveKind::Plunge).unwrap();
    let (c0, t) = (c[i], unit(c[i], c[i + 1]));
    let n = unit(p3(0.0, 0.0, c0.z), c0);
    let w = p3(t.y * n.z - t.z * n.y, t.z * n.x - t.x * n.z, t.x * n.y - t.y * n.x);
    let at = |s: f64, b: f64| {
        p3(c0.x + s * t.x + 3.5 * n.x + b * w.x, c0.y + s * t.y + 3.5 * n.y + b * w.y, c0.z + s * t.z + 3.5 * n.z + b * w.z)
    };
    let mut plated = facets;
    if let Some((s0, s1)) = plate {
        plated.push(Triangle::new(at(-s1, -1.0), at(-s0, -1.0), at(-s0, 1.0)));
        plated.push(Triangle::new(at(-s1, -1.0), at(-s0, 1.0), at(-s1, 1.0)));
    }
    q.pass_lead = RotaryLead::Tangential { radius: 1.0 };
    let on = rotary_flow(&chains, &plated, &stated_axis(), &q, &AxisControl::default()).unwrap();
    no_swept_gouge(&on, &plated, BALL_R);
    (c0, on)
}

/// Pass 1 kept its plunge for a column read naming `part`, not for the
/// ball read, and the plunge lands on its start as the off program's does.
fn column_refused(c0: Point3, on: &Toolpath, part: &str) {
    let held: Vec<&String> = on.notes.iter().filter(|n| n.contains("pass 1 of band 1 keeps its plunge")).collect();
    let want = format!("the {part} above it");
    assert!(
        held.iter().any(|n| n.contains(&want) && n.contains("a face overhangs the lead")),
        "the column read names pass 1 and the {part}: {:?}",
        on.notes
    );
    assert!(!held.iter().any(|n| n.contains("gouge")), "the ball read passes the lead: {:?}", on.notes);
    let j = on.moves.iter().position(|m| m.kind == MoveKind::Plunge).unwrap();
    assert!(same(centres(on)[j], c0), "pass 1 plunges onto its start, as the lead-off program does");
}

fn pass_1_led(on: &Toolpath) -> bool {
    !on.notes.iter().any(|n| n.contains("pass 1 of band 1 keeps"))
}

/// #6762 part 1b: Rotary Flow's leads read the tool's column. A plate
/// 1.25 to 2 mm behind pass 1's start: the ball on the 1 mm lead (at most
/// 1 mm behind, 2 mm out) stays more than its radius off it, and the
/// radial plunge at the start passes 1.25 mm from its edge, but the tool
/// above the lead's far side runs through it. The ball-only read cannot
/// see that face. The column read refuses the lead, and the pass keeps
/// its plunge.
#[test]
fn a_face_over_the_lead_that_only_the_tool_column_meets_keeps_the_plunge_and_names_the_pass() {
    let tool = ball(2.0);
    let (c0, on) = plated_groove(&tool, Some((1.25, 2.0)));
    column_refused(c0, &on, "tool");
    // Without the plate the same lead is written onto pass 1.
    let (_, clear) = plated_groove(&tool, None);
    assert!(pass_1_led(&clear), "{:?}", clear.notes);
}

/// #6762 part 1b: the column is the real tool's. A 6 mm shank over a 2 mm
/// ball (flutes 2 mm long) under a plate 2.6 to 3.5 mm behind pass 1's
/// start: the ball's own column clears the plate by 1.6 mm, so the plain
/// ball's lead is written, but the shank's 3 mm radius reaches it. The
/// lead is refused by name and the pass keeps its plunge.
#[test]
fn a_shank_wider_than_the_ball_under_an_overhang_keeps_the_plunge_and_names_the_shank() {
    let plate = Some((2.6, 3.5));
    let (_, slim) = plated_groove(&ball(2.0), plate);
    assert!(pass_1_led(&slim), "the ball's column clears the plate: {:?}", slim.notes);
    let mut wide = ball(2.0);
    (wide.flute_len, wide.shank_d) = (2.0, 6.0);
    let (c0, on) = plated_groove(&wide, plate);
    column_refused(c0, &on, "shank");
    assert!(on.notes.iter().any(|n| n.contains("inside its 3.000 mm radius")), "{:?}", on.notes);
}

/// #6762 part 1b: a Spiral band that stays in the cut takes no lead
/// between its passes - one lead-in onto the spiral, one lead-out off it.
#[test]
fn a_spiral_band_that_stays_in_the_cut_takes_one_lead_in_and_one_lead_out() {
    let facets = prism(12, R_ROOT, 0.0, 4.0);
    let chains = vec![ring(12, R_ROOT, 0.0), ring(12, R_ROOT, 4.0)];
    let tool = ball(2.0);
    let mut q = params(&tool, Some(0.9));
    q.link_style = camcraft_motion::multiaxis::RotaryLinkStyle::Spiral;
    q.pass_lead = RotaryLead::Tangential { radius: 2.0 };
    let on = rotary_flow(&chains, &facets, &stated_axis(), &q, &AxisControl::default()).unwrap();
    no_gouge(&on, &facets, BALL_R);
    no_swept_gouge(&on, &facets, BALL_R);
    assert!(on.notes.iter().any(|n| n.contains("1 lead-ins and 1 lead-outs written")), "{:?}", on.notes);
    assert_eq!(on.moves.iter().filter(|m| m.kind == MoveKind::Plunge).count(), 1, "one plunge, onto the lead-in's circle");
}

/// #6762 part 1b (the pre-review's NIT 5): the lead-OUT reads the tool's
/// column too. The groove of [`plated_groove`], a plate 3.5 mm out over
/// the ground 1.25 to 2 mm past pass 1's end, along its travel: the ball
/// on the 1 mm lead-out (at most 1 mm past the end, 2 mm out) stays more
/// than its radius off it, but the tool above the lead-out's far side
/// runs through it. The lead-out is refused by name and pass 1 keeps its
/// lift; with no plate it is written.
#[test]
fn a_face_over_the_lead_out_that_only_the_tool_column_meets_keeps_the_lift_and_names_the_pass() {
    let tool = ball(2.0);
    let (facets, chains) = (groove(N_CIRC, TURNS, 0.0), root_pair(N_CIRC, TURNS, 0.0));
    let mut q = params(&tool, Some(0.9));
    q.clearance = 20.0;
    let off = rotary_flow(&chains, &facets, &stated_axis(), &q, &AxisControl::default()).unwrap();
    let c = centres(&off);
    // Pass 1's end: the station before the first move that leaves along
    // the radial after the first plunge.
    let i0 = off.moves.iter().position(|m| m.kind == MoveKind::Plunge).unwrap();
    let e = (i0 + 2..c.len()).find(|&i| off.moves[i - 1].kind == MoveKind::Feed && cyl(c[i]).1 > cyl(c[i - 1]).1 + 1.0).unwrap() - 1;
    let (ce, t) = (c[e], unit(c[e - 1], c[e]));
    let n = unit(p3(0.0, 0.0, ce.z), ce);
    let w = p3(t.y * n.z - t.z * n.y, t.z * n.x - t.x * n.z, t.x * n.y - t.y * n.x);
    let at = |s: f64, b: f64| p3(ce.x + s * t.x + 3.5 * n.x + b * w.x, ce.y + s * t.y + 3.5 * n.y + b * w.y, ce.z + s * t.z + 3.5 * n.z + b * w.z);
    let run = |plate: bool| {
        let mut plated = facets.clone();
        if plate {
            plated.push(Triangle::new(at(1.25, -1.0), at(2.0, -1.0), at(2.0, 1.0)));
            plated.push(Triangle::new(at(1.25, -1.0), at(2.0, 1.0), at(1.25, 1.0)));
        }
        let mut q = params(&tool, Some(0.9));
        (q.clearance, q.pass_lead) = (20.0, RotaryLead::Tangential { radius: 1.0 });
        let on = rotary_flow(&chains, &plated, &stated_axis(), &q, &AxisControl::default()).unwrap();
        no_swept_gouge(&on, &plated, BALL_R);
        on
    };
    let on = run(true);
    let held: Vec<&String> = on.notes.iter().filter(|n| n.contains("pass 1 of band 1 keeps its lift")).collect();
    assert!(
        held.iter().any(|n| n.contains("lead-out is not written") && n.contains("the tool above it") && n.contains("a face overhangs the lead")),
        "the column read names pass 1's lead-out: {:?}",
        on.notes
    );
    assert!(!held.iter().any(|n| n.contains("gouge")), "the ball read passes the lead-out: {:?}", on.notes);
    let clear = run(false);
    assert!(!clear.notes.iter().any(|n| n.contains("pass 1 of band 1 keeps")), "with no plate the lead-out is written: {:?}", clear.notes);
}
