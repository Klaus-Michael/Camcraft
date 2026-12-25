//! #6762 part 1b: Rotary Flow's tangential lead through the operation
//! layer, on the laid bar's neck band (the rotary suite's fixture) on
//! the microARC's stated A. With the lead on, every pass enters and
//! leaves along a proven half circle: no plunge lands on the finished
//! neck and no lift leaves it along the radial, the kernel's notes
//! count the leads, and the program verifies with nothing that holds
//! the post. The lead edits the generation stamp; off says nothing
//! and stays the program it was (the Flow goldens pin its bytes).
//!
//! Provenance: our own fixture (`common::rotary_bar`) over our own
//! machine file and commands; nothing of vendor binaries.
//!
//! Gate map (M4.4): covers app::operation (the RotaryFlow arm, its
//! stamp), camcraft-motion (rotary_flow, rotary_lead), app::verify.

use flecs_ecs::prelude::World;

use camcraft_app::cl::{Move, MoveKind, Toolpath};
use camcraft_app::commands::{AddTool, CreateOperation, History, ImportModel, LoadMachine, SetStock};
use camcraft_app::geometry::{Mesh, Point3, quat_from_axis_angle};
use camcraft_app::model;
use camcraft_app::multiaxis::RotaryLead;
use camcraft_app::operation::{GenStamp, OpParams};
use camcraft_app::schema::{Location, Operation};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::verify::Warning;

use crate::common::rotary_bar::{BAR_R, HALF_L, Kind, MERIDIAN, R, band_picks, laid_at, params};

/// The finished neck's ball-centre radius: the r5 neck plus the ball.
const NECK_C: f64 = 5.0 + R;

fn world_with(lead: RotaryLead) -> World {
    world_leaned(lead, (0.0, 0.0))
}

/// The neck band with `lead`, the pass leaned `lean_deg` along its travel
/// (#7362) or shifted `shift` mm beside the axis (#6037).
fn world_leaned(lead: RotaryLead, (lean_deg, shift): (f64, f64)) -> World {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    let tool = catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("catalog ball");
    h.execute(&world, AddTool::new(&world, "BN-0600", tool).expect("tool"));
    h.execute(&world, LoadMachine::builtin(&world, "Tormach 770MX + microARC 4").expect("machine"));
    let loc = Location { pos: Point3::new(-HALF_L, 0.0, 0.0), rot: quat_from_axis_angle(1, std::f64::consts::FRAC_PI_2) };
    let stock = SetStock::new(&world, StockShape::Cylinder { diameter: 2.0 * BAR_R, height: 2.0 * HALF_L }, loc);
    h.execute(&world, stock.expect("bar stock"));
    h.execute(&world, ImportModel::from_mesh("bar", Mesh::from_facets(laid_at(72))));
    let mut p = params(Kind::Flow);
    if let OpParams::RotaryFlow { pass_lead, lead_deg, lateral_shift, .. } = &mut p {
        (*pass_lead, *lead_deg, *lateral_shift) = (lead, lean_deg, shift);
    }
    h.execute(&world, CreateOperation::new(&world, "OP", "BN-0600", band_picks(&world), p).expect("create"));
    world
}

fn generate(world: &World) -> (Toolpath, Vec<Warning>) {
    let e = model::find_by_name(world, "OP").expect("op");
    let op: Operation = model::operation_of(world, &e).expect("operation");
    camcraft_app::operation::generate(world, &op, "OP").unwrap_or_else(|e| panic!("the band generates: {e}"))
}

fn stamp(world: &World) -> Option<GenStamp> {
    let e = model::find_by_name(world, "OP").expect("op");
    let op = model::operation_of(world, &e).expect("operation");
    camcraft_app::operation::current_stamp(world, &op.tool, &op.src, &op.params, "OP", op.setup.as_deref())
}

/// The ball centre of a move about the laid bar's axis (world X): the
/// tip pushed back out along its own pose by the ball radius.
fn centre(m: &Move) -> Point3 {
    let a = m.axis.unwrap_or([0.0, 0.0, 0.0]);
    Point3::new(m.to.x + a[0] * R, m.to.y + a[1] * R, m.to.z + a[2] * R)
}

fn rho(p: Point3) -> f64 {
    p.y.hypot(p.z)
}

#[test]
fn the_lead_on_leaves_no_radial_plunge_or_lift_on_the_neck_and_verifies_clean() {
    let (off, _) = generate(&world_with(RotaryLead::None));
    let on_world = world_with(RotaryLead::Tangential { radius: 0.5 });
    let (on, warns) = generate(&on_world);
    let held: Vec<&Warning> = warns.iter().filter(|w| w.blocks_post()).collect();
    assert!(held.is_empty(), "verify holds the post on the leads: {held:?}");
    let notes = on.notes.join("\n");
    assert!(!notes.contains("keeps its"), "every lead fits on the neck: {notes}");
    let count = |p: &Toolpath| p.moves.iter().filter(|m| m.kind == MoveKind::Plunge).count();
    let written = notes
        .split("tangential leads of 0.500 mm radius - ")
        .nth(1)
        .and_then(|t| t.split(' ').next())
        .and_then(|n| n.parse::<usize>().ok())
        .unwrap_or_else(|| panic!("the lead count is said: {notes}"));
    assert_eq!(written, count(&off), "one lead-in for every pass the off program plunged onto: {notes}");
    // The off program plunges onto the neck; the lead-on program lands
    // each plunge on its lead circle, 2r out, and feeds the rest.
    assert!(off.moves.iter().any(|m| m.kind == MoveKind::Plunge && rho(centre(m)) < NECK_C + 0.05), "the off fixture plunges onto the neck");
    for (i, m) in on.moves.iter().enumerate().filter(|(_, m)| m.kind == MoveKind::Plunge) {
        assert!(rho(centre(m)) > NECK_C + 0.9, "move {i}: a plunge lands on the finished neck at R {:.3}", rho(centre(m)));
    }
    // No move leaves the neck along the radial: a lead-out's first
    // chord runs along the pass, not out of it.
    for (i, w) in on.moves.windows(2).enumerate() {
        let (a, b) = (centre(&w[0]), centre(&w[1]));
        let d = b - a;
        let len = d.dot(d).sqrt();
        if rho(a) < NECK_C + 0.05 && len > 1e-6 && rho(b) > rho(a) {
            let out = (rho(b) - rho(a)) / len;
            assert!(out < 0.9, "move {}: a radial lift off the finished neck ({out:.3} of the move is radial)", i + 1);
        }
    }
    assert!(on.moves.len() > off.moves.len(), "the leads add their chords");
    assert!(!off.notes.iter().any(|n| n.contains("tangential lead")), "the lead off says nothing");
}

#[test]
fn the_lead_edits_the_stamp_and_off_adds_nothing() {
    let (off, on) = (stamp(&world_with(RotaryLead::None)), stamp(&world_with(RotaryLead::Tangential { radius: 0.5 })));
    assert!(off.is_some() && on.is_some(), "both ops stamp");
    // The lead off adds no byte: the stamp is main's own for this op
    // (retaken on main c25314ad66 for #7207's `lost_salt`), so no saved Rotary
    // Flow op reads as stale once this lands. A toolchain bump that
    // moves `DefaultHasher` moves this literal too: retake it on main.
    assert_eq!(off, Some(GenStamp(0x13dd_ab9a_ed71_b608)), "the lead-off stamp moved: {off:x?}");
    assert_ne!(off, on, "a lead edit regenerates");
    assert_ne!(stamp(&world_with(RotaryLead::Tangential { radius: 0.75 })), on, "the radius is in the stamp");
}

fn axis_of(m: &Move) -> Point3 {
    let a = m.axis.expect("every move states its pose");
    Point3::new(a[0], a[1], a[2])
}

fn angle(a: Point3, b: Point3) -> f64 {
    (a.dot(b) / (a.dot(a) * b.dot(b)).sqrt()).clamp(-1.0, 1.0).acos()
}

/// The radial of a ball centre about the laid bar's axis (world X).
fn radial(c: Point3) -> Point3 {
    Point3::new(0.0, c.y, c.z)
}

/// #6762 part 1b: under a 15 degree lean (#7362) and under a 1 mm shift
/// (#6037), every lead is written and verify holds nothing; each
/// lead-in's chords keep one tool axis from the plunge to the join, and
/// that axis is the pass's own there - the tool turns at the join no more
/// than the part does between the join and the next station.
#[test]
fn a_leaned_or_shifted_pass_takes_leads_that_keep_the_join_pose() {
    for (lean, shift) in [(15.0, 0.0), (0.0, 1.0)] {
        let (p, warns) = generate(&world_leaned(RotaryLead::Tangential { radius: 0.5 }, (lean, shift)));
        let held: Vec<&Warning> = warns.iter().filter(|w| w.blocks_post()).collect();
        assert!(held.is_empty(), "lean {lean} shift {shift}: verify holds the post on the leads: {held:?}");
        let notes = p.notes.join("\n");
        assert!(!notes.contains("keeps its") && notes.contains("tangential leads of 0.500 mm"), "lean {lean} shift {shift}: {notes}");
        let ms = &p.moves;
        let mut leads = 0;
        let mut lean_seen = 0.0f64;
        for j in (0..ms.len()).filter(|&j| ms[j].kind == MoveKind::Plunge) {
            let mut i = j;
            while i + 1 < ms.len() && ms[i + 1].kind == MoveKind::Feed && ms[i + 1].axis == ms[j].axis {
                i += 1;
            }
            assert!(i - j >= 3 && i + 1 < ms.len(), "lean {lean} shift {shift}: move {j} is not a chorded lead-in");
            let turn = angle(axis_of(&ms[i]), axis_of(&ms[i + 1]));
            let part = angle(radial(centre(&ms[i])), radial(centre(&ms[i + 1])));
            assert!(turn <= part + 1e-4, "lean {lean} shift {shift}: move {i}: the tool turns {turn:.5} rad at the join, the part {part:.5}");
            lean_seen = lean_seen.max(angle(axis_of(&ms[i + 1]), radial(centre(&ms[i + 1]))));
            leads += 1;
        }
        assert!(leads > 0, "lean {lean} shift {shift}: no lead-in read");
        if lean > 0.0 {
            assert!(lean_seen > 10f64.to_radians(), "the passes lean: {lean_seen:.4} rad");
        }
    }
}

/// #6762 part 1b x #7470 / #7409: a lead is not yet proved on a
/// stepdown level (its start and arc are read against the part, not the
/// level's stock or floor) nor, end to end through the operation, with a
/// stock to leave, so each combination is refused by name, never written
/// unproved and never dropped in silence (#7839 lifts it); the same op
/// with the lead off generates. Since the port onto #8018's reader the
/// refusal stands in the operation (`generate/flow_lead.rs`), not in the
/// kernel, whose own pins drive a lead with a leave and a stepdown.
#[test]
fn the_lead_with_a_stepdown_or_a_stock_to_leave_is_refused_by_name() {
    let cases = [
        (0.0, Some(1.0), "is not proved on a stepdown level"),
        (0.3, Some(1.0), "is not proved on a stepdown level"),
        (0.3, None, "is not proved with a stock to leave"),
    ];
    for (s, step, why) in cases {
        for lead in [RotaryLead::Tangential { radius: 0.5 }, RotaryLead::None] {
            let world = world_with(lead);
            let e = model::find_by_name(&world, "OP").expect("op");
            let mut op: Operation = model::operation_of(&world, &e).expect("operation");
            if let OpParams::RotaryFlow { stock_to_leave, stepdown, .. } = &mut op.params {
                (*stock_to_leave, *stepdown) = (s, step);
            }
            match (camcraft_app::operation::generate(&world, &op, "OP"), lead) {
                (Err(e), RotaryLead::Tangential { .. }) => {
                    let e = e.to_string();
                    assert!(e.contains("Rotary Flow: the tangential lead") && e.contains(why), "s {s} step {step:?}: {e}");
                }
                (Ok(_), RotaryLead::None) => {}
                (got, _) => panic!("s {s} step {step:?} lead {lead:?}: {:?}", got.map(|(p, _)| p.notes)),
            }
        }
    }
}

/// The signed distance from the meridian point `(z, rho)` to the laid
/// bar's solid of revolution (`MERIDIAN`, closed along its axis): below
/// 0 inside it. The exact part, not its facets.
fn off_bar(z: f64, rho: f64) -> f64 {
    let mut poly: Vec<(f64, f64)> = MERIDIAN.iter().map(|&(r, z)| (z, r)).collect();
    poly.push(poly[0]);
    let (mut d, mut inside) = (f64::INFINITY, false);
    for w in poly.windows(2) {
        let ((ax, ay), (bx, by)) = (w[0], w[1]);
        let (ex, ey) = (bx - ax, by - ay);
        let t = (((z - ax) * ex + (rho - ay) * ey) / (ex * ex + ey * ey)).clamp(0.0, 1.0);
        d = d.min((z - ax - t * ex).hypot(rho - ay - t * ey));
        if (ay > rho) != (by > rho) && z < ax + (rho - ay) / (by - ay) * ex {
            inside = !inside;
        }
    }
    if inside { -d } else { d }
}

/// `a + d * s`.
fn along(a: Point3, d: Point3, s: f64) -> Point3 {
    Point3::new(a.x + d.x * s, a.y + d.y * s, a.z + d.z * s)
}

/// The least clearance, less each band's radius, between the real
/// BN-0600 (the ball, its flute, shank and holder as the catalog states
/// them) and the laid bar, over the posted `moves`, each sampled along
/// its length under its own pose; `stock` reads the bar stock's
/// cylinder (`BAR_R`) instead.
fn tool_clearance<'a>(moves: impl Iterator<Item = &'a Move>, stock: bool) -> f64 {
    let t = catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("catalog ball");
    let fl = t.flute_len - R;
    let bands = [(0.0, fl, R), (fl, fl + t.shank_len, 0.5 * t.shank_d), (fl + t.shank_len, fl + t.shank_len + t.holder_len, 0.5 * t.holder_d)];
    let off = |q: Point3| if stock { (q.y.hypot(q.z) - BAR_R).max(q.x.abs() - HALF_L) } else { off_bar(q.x, q.y.hypot(q.z)) };
    let mut worst = f64::INFINITY;
    for m in moves {
        let up = axis_of(m);
        for i in 0..=20 {
            let u = f64::from(i) / 20.0;
            let tip = along(m.from, m.to - m.from, u);
            let c = along(tip, up, R);
            worst = worst.min(off(c) - R);
            for &(lo, hi, rad) in bands.iter().filter(|b| b.2 > 0.0 && b.1 > b.0) {
                for j in 0..=40 {
                    worst = worst.min(off(along(c, up, lo + (hi - lo) * f64::from(j) / 40.0)) - rad);
                }
            }
        }
    }
    worst
}

/// The port onto #8018's whole-tool reader (#6762 part 1b, #7985): with
/// the lead on, radial, leaned 15 degrees and shifted 1 mm, no move the
/// lead adds (every posted move the lead-off program does not hold, the
/// plunge, the arc chords, the lift and the air turn) brings the real
/// tool - ball, flute, shank or holder - into the exact bar (an
/// independent checker: the solid of revolution, not the kernel's facets
/// or its reader), and no rapid of the program enters the bar stock.
/// The passes themselves are main's and are not judged here.
#[test]
fn the_lead_never_brings_the_tool_into_the_part_or_a_rapid_into_the_stock() {
    for (lean, shift) in [(0.0, 0.0), (15.0, 0.0), (0.0, 1.0)] {
        let (off, _) = generate(&world_leaned(RotaryLead::None, (lean, shift)));
        let (p, _) = generate(&world_leaned(RotaryLead::Tangential { radius: 0.5 }, (lean, shift)));
        let held = |m: &Move| off.moves.iter().any(|o| o.from == m.from && o.to == m.to && o.axis == m.axis && o.kind == m.kind);
        let added: Vec<&Move> = p.moves.iter().filter(|m| !held(m)).collect();
        assert!(added.len() > 100, "lean {lean} shift {shift}: the leads add their moves: {}", added.len());
        let part = tool_clearance(added.iter().copied(), false);
        assert!(part > -0.01, "lean {lean} shift {shift}: a lead brings the tool {:.4} mm into the part", -part);
        let stock = tool_clearance(p.moves.iter().filter(|m| m.kind == MoveKind::Rapid), true);
        assert!(stock > -0.01, "lean {lean} shift {shift}: a rapid runs the tool {:.4} mm into the stock", -stock);
    }
}
