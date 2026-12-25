//! #3370: the solid law reads a meridian cutter's own outline: a tapered
//! ball nose, a flat-tip taper, a roundover bit and a cove bit each find a
//! gouge that is there and pass a clear move past a part wall, and a pilot
//! bearing that touches the wall is steel on the part, not a cut.
//! Provenance: plane geometry of the spun side view (the tool meridian of
//! #3367); our own code, per the Clean-Room Protocol.
//!
//! Gate map: covers the meridian cutters of camcraft_sim::verify::{probe,
//! solid}.

use super::undercut_laws::mv;
use camcraft_sim::cl::{MoveKind, Toolpath};
use camcraft_sim::geometry::{Point3, Triangle};
use camcraft_sim::geo2d::Point2;
use camcraft_sim::verify::{solid_hits, solid_hits_relieved, CornerReliefZone, Cutter, SolidLaw, Warning};
use camcraft_tools::form_mill::{settle, FormPreset, FormSpec};
use camcraft_tools::meridian::Bound;
use camcraft_tools::taper::TaperTip;
use camcraft_tools::tools::{Tool, ToolKind};
use camcraft_tools::undercut::cutter;

const LAW: SolidLaw = SolidLaw { step: 0.25, allow: 0.01, hole_walls: false };
/// How far the wall stands off the cutter, or into it, mm.
const GAP: f64 = 0.05;

/// The part: a closed block x 0..30, y -30..30, z -25..0. Its wall at x
/// = 0 faces the cutter, which rides along y at x = -d.
fn block() -> Vec<Triangle> {
    let (x0, x1, y0, y1, z0, z1) = (0.0, 30.0, -30.0, 30.0, -25.0, 0.0);
    let p = Point3::new;
    let mut v = Vec::new();
    let mut quad = |a: Point3, b: Point3, c: Point3, d: Point3| {
        v.push(Triangle { a, b, c });
        v.push(Triangle { a, b: c, c: d });
    };
    quad(p(x0, y0, z0), p(x0, y1, z0), p(x1, y1, z0), p(x1, y0, z0));
    quad(p(x0, y0, z1), p(x1, y0, z1), p(x1, y1, z1), p(x0, y1, z1));
    quad(p(x0, y0, z0), p(x0, y0, z1), p(x0, y1, z1), p(x0, y1, z0));
    quad(p(x1, y0, z0), p(x1, y1, z0), p(x1, y1, z1), p(x1, y0, z1));
    quad(p(x0, y0, z0), p(x1, y0, z0), p(x1, y0, z1), p(x0, y0, z1));
    quad(p(x0, y1, z0), p(x0, y1, z1), p(x1, y1, z1), p(x1, y1, z0));
    v
}

/// One feed along the wall with the axis `d` off it and the tip `h`
/// under the part's top: the cutter's band `[0, h]` faces the wall.
fn ride(d: f64, h: f64) -> Toolpath {
    Toolpath::new(vec![mv(MoveKind::Feed, (-d, -10.0, -h), (-d, 10.0, -h))])
}

/// The tool's true radius at height `z` above its tip, read from the
/// tools crate's meridian (an independent reading of the same outline)
/// with a split far finer than the gap.
fn rho(t: &Tool, z: f64) -> f64 {
    let m = t.meridian().expect("a sound meridian");
    let atoms = m.atoms(Bound::Outer, 1e-6).expect("atoms");
    atoms.iter().filter(|a| a.z0 <= z && z <= a.z1).map(|a| a.rho(z)).fold(0.0, f64::max)
}

fn taper(d: f64, angle: f64, fl: f64, form: TaperTip, td: f64, cr: f64) -> Tool {
    Tool { corner_r: cr, tip_form: form, tip_diameter: td, ..cutter(ToolKind::Taper, d, fl, d, 30.0, angle) }
}

fn form(preset: FormPreset, pilot_len: f64) -> Tool {
    let mut t = cutter(ToolKind::FormMill, 1.0, 1.0, 12.7, 30.0, 0.0);
    t.form = Some(FormSpec::from_preset(preset, pilot_len).expect("preset"));
    settle(&mut t);
    t
}

/// The tool's outline faces the wall up to height `h`: a wall `GAP` off
/// its radius there is clear, and the flat cylinder of its diameter
/// (the reading before #3370) convicts it; a wall `GAP` into it gouges.
fn judges_its_outline(name: &str, t: &Tool, h: f64) {
    let (wall, r) = (block(), rho(t, h));
    let c = Cutter::of(t);
    assert!(c.outline.is_some(), "{name}: the cutter reads the outline");
    assert!(solid_hits(&ride(r + GAP, h), &wall, &c, &LAW).is_empty(), "{name}: a wall {GAP} mm off the outline is clear");
    assert_eq!(
        solid_hits(&ride(r + GAP, h), &wall, &Cutter::flat(&t.geom()), &LAW),
        vec![Warning::Gouge { at: 0 }],
        "{name}: the flat cylinder over-reports the same move"
    );
    assert_eq!(
        solid_hits(&ride(r - GAP, h), &wall, &c, &LAW),
        vec![Warning::Gouge { at: 0 }],
        "{name}: a wall {GAP} mm into the outline is a gouge"
    );
}

#[test]
fn a_tapered_ball_nose_is_judged_by_its_outline() {
    let t = taper(10.0, 10.0, 20.0, TaperTip::Ball, 0.0, 1.0);
    judges_its_outline("tapered ball nose", &t, 8.0);
}

#[test]
fn a_flat_tip_taper_is_judged_by_its_outline() {
    let t = taper(10.0, 60.0, 15.0, TaperTip::Flat, 4.0, 0.5);
    judges_its_outline("flat-tip taper", &t, 2.0);
    // The flat face reaches 2 mm out at the tip, where the sharp cone of
    // the same angle has almost no radius: that reading missed the gouge.
    let (wall, h) = (block(), 0.3);
    let path = ride(rho(&t, h) - GAP, h);
    let sharp = Cutter { outline: None, tip_angle: t.tip_angle, ..Cutter::of(&t) };
    assert!(solid_hits(&path, &wall, &sharp, &LAW).is_empty(), "the sharp cone sits inside the flat tip");
    assert_eq!(solid_hits(&path, &wall, &Cutter::of(&t), &LAW), vec![Warning::Gouge { at: 0 }]);
    // #3370 review: with its outline dropped, the flat cylinder stands in
    // and still finds the gouge; the cone angle is no longer kept.
    let dropped = Cutter { outline: None, ..Cutter::of(&t) };
    assert_eq!(solid_hits(&path, &wall, &dropped, &LAW), vec![Warning::Gouge { at: 0 }]);
}

#[test]
fn a_roundover_bit_is_judged_by_its_concave_outline() {
    let t = form(FormPreset::Roundover { radius: 6.35, pilot_radius: 3.0, height: 9.5 }, 0.0);
    judges_its_outline("roundover", &t, 4.0);
}

#[test]
fn a_cove_bit_is_judged_by_its_convex_outline() {
    let t = form(FormPreset::Cove { radius: 6.35, pilot_radius: 3.0, height: 9.5 }, 0.0);
    judges_its_outline("cove", &t, 4.0);
}

#[test]
fn a_pilot_on_the_wall_is_steel_on_the_part_not_a_gouge() {
    let t = form(FormPreset::Roundover { radius: 6.35, pilot_radius: 3.0, height: 9.5 }, 3.0);
    let c = Cutter::of(&t);
    assert!((c.pilot_top() - 3.0).abs() <= 1e-9, "the pilot band ends at its length");
    // The part's top stands inside the pilot band: only the pilot faces
    // the wall, and it presses GAP into it.
    let (wall, h) = (block(), 1.5);
    let pilot_r = rho(&t, h);
    let w = solid_hits(&ride(pilot_r - GAP, h), &wall, &c, &LAW);
    assert!(matches!(w.as_slice(), [Warning::ShankHit { at: 0, part: true, .. }]), "{w:?}");
    assert!(solid_hits(&ride(pilot_r + GAP, h), &wall, &c, &LAW).is_empty(), "a pilot clear of the wall");
}

#[test]
fn a_short_flute_shoulder_over_a_narrow_shank_gouges() {
    // #3370 review: the flute ends on the cone (r 3.15) and steps out to
    // r 5 at its top over an r 3 shank. With the part 0.5 mm over that
    // shoulder and the wall GAP inside its radius, only the shoulder cuts.
    let t = Tool { tip_form: TaperTip::Flat, tip_diameter: 4.0, ..cutter(ToolKind::Taper, 10.0, 2.0, 6.0, 30.0, 60.0) };
    let path = ride(5.0 - GAP, 2.5);
    assert_eq!(solid_hits(&path, &block(), &Cutter::of(&t), &LAW), vec![Warning::Gouge { at: 0 }]);
}

#[test]
fn an_ogee_step_on_the_parts_top_is_a_seat_not_a_gouge() {
    // #3370 review: the ogee's concave arc reaches r 7 at 4 mm and steps
    // out to r 8.5. With the axis 7.5 mm off the wall and the step flush
    // on the part's top, the step's face rests on the top: no gouge.
    let t = form(FormPreset::Ogee { radius: 4.0, radius2: 4.0, step: 1.5, pilot_radius: 3.0, height: 12.0 }, 0.0);
    let c = Cutter::of(&t);
    assert!(solid_hits(&ride(7.5, 4.0), &block(), &c, &LAW).is_empty(), "the step rests on the top");
    // The seat is the tip's allowance only: the step pushed GAP under
    // the top cuts into the wall.
    assert_eq!(solid_hits(&ride(7.5, 4.0 + GAP), &block(), &c, &LAW), vec![Warning::Gouge { at: 0 }]);
}

/// A form mill drawn as `points` (`[z, r, arc]`) with a pilot of
/// `pilot_len`.
fn drawn(points: Vec<[f64; 3]>, pilot_len: f64) -> Tool {
    let mut t = cutter(ToolKind::FormMill, 1.0, 1.0, 12.7, 30.0, 0.0);
    t.form = Some(FormSpec { preset: None, pilot_len, points });
    settle(&mut t);
    t
}

/// One feed across the block's middle with the tip `h` under its top.
fn buried(h: f64) -> Toolpath {
    Toolpath::new(vec![mv(MoveKind::Feed, (15.0, -1.0, -h), (15.0, 1.0, -h))])
}

/// #3370 review: a step that rests on the top within the allowance (a
/// seat) crosses nothing, and neither does the 4 mm tip buried 2 mm in
/// the part under it. The containment test read the whole stack, which
/// stands above the part, and the move passed clean.
#[test]
fn a_tip_buried_under_a_seated_step_gouges() {
    let t = drawn(vec![[0.0, 0.0, 0.0], [0.0, 4.0, 0.0], [2.0, 4.0, 0.0], [2.0, 6.0, 0.0], [10.0, 6.0, 0.0]], 0.0);
    let c = Cutter::of(&t);
    assert!(c.outline.is_some(), "the cutter reads the outline");
    assert_eq!(solid_hits(&buried(2.0 + 0.005), &block(), &c, &LAW), vec![Warning::Gouge { at: 0 }]);
}

/// #3370 review: the step over a pilot is no seat. Its cutting face
/// 0.005 mm into the top is a cut into the part, not steel resting on
/// it, whatever the buried pilot under it reads.
#[test]
fn the_step_over_a_pilot_is_no_seat() {
    let t = drawn(vec![[0.0, 0.0, 0.0], [0.0, 3.0, 0.0], [3.0, 3.0, 0.0], [3.0, 6.0, 0.0], [10.0, 6.0, 0.0]], 3.0);
    let c = Cutter::of(&t);
    assert!((c.pilot_top() - 3.0).abs() < 1e-9, "the pilot band is 3 mm");
    assert_eq!(solid_hits(&buried(3.0 + 0.005), &block(), &c, &LAW), vec![Warning::Gouge { at: 0 }]);
}

/// #3370 review: a relief corridor grants a cut, and a pilot does not
/// cut. The 3 mm pilot is buried in the part inside the corridor. A
/// granted crossing of the shank (short flute) or of the flute (long
/// flute) must not hide it.
#[test]
fn a_relief_corridor_does_not_hide_a_buried_pilot() {
    let p = |y| Point2::new(15.0, y);
    let zone = CornerReliefZone { corner: p(-10.0), start: p(-10.0), end: p(10.0), radius: 6.0, z_bottom: -12.0, z_top: 0.0 };
    for (name, flute, tip) in [("shank granted", 5.0, 8.0), ("flute granted", 10.0, 5.0)] {
        let mut t = drawn(vec![[0.0, 0.0, 0.0], [0.0, 3.0, 0.0], [3.0, 3.0, 0.0], [3.0, 6.0, 0.0], [flute, 6.0, 0.0]], 3.0);
        t.shank_d = 10.0;
        let c = Cutter::of(&t);
        assert!((c.pilot_top() - 3.0).abs() < 1e-9, "{name}: the pilot band is 3 mm");
        let w = solid_hits_relieved(&buried(tip), &block(), &c, &LAW, &[zone]);
        assert!(matches!(w.as_slice(), [Warning::ShankHit { at: 0, part: true, .. }]), "{name}: {w:?}");
    }
}

/// #3370 review: the shank keeps its relief grant beside a pilot. The
/// flutes clear the wall by 0.5 mm; the wider shank is 0.5 mm into it,
/// inside the corridor. Without the corridor the same move is a hit.
#[test]
fn a_relief_corridor_still_grants_the_shank_of_a_piloted_cutter() {
    let mut t = drawn(vec![[0.0, 0.0, 0.0], [0.0, 3.0, 0.0], [3.0, 3.0, 0.0], [3.0, 4.0, 0.0], [5.0, 4.0, 0.0]], 3.0);
    t.shank_d = 10.0;
    let c = Cutter::of(&t);
    assert!((c.pilot_top() - 3.0).abs() < 1e-9, "the pilot band is 3 mm");
    let p = |y| Point2::new(-4.5, y);
    let zone = CornerReliefZone { corner: p(-20.0), start: p(-20.0), end: p(20.0), radius: 6.0, z_bottom: -26.0, z_top: 0.0 };
    let bare = solid_hits(&ride(4.5, 8.0), &block(), &c, &LAW);
    assert!(matches!(bare.as_slice(), [Warning::ShankHit { at: 0, part: true, .. }]), "no corridor: {bare:?}");
    let w = solid_hits_relieved(&ride(4.5, 8.0), &block(), &c, &LAW, &[zone]);
    assert!(w.is_empty(), "the corridor grants the shank: {w:?}");
}

/// #3370 review: the rapid law asks about the pilot too. A rapid with
/// the tip 2 mm under the part's top takes only the 3 mm pilot into it.
#[test]
fn a_rapid_that_takes_only_the_pilot_into_the_part_is_named() {
    let t = drawn(vec![[0.0, 0.0, 0.0], [0.0, 3.0, 0.0], [3.0, 3.0, 0.0], [3.0, 6.0, 0.0], [10.0, 6.0, 0.0]], 3.0);
    let c = Cutter::of(&t);
    assert!((c.pilot_top() - 3.0).abs() < 1e-9, "the pilot band is 3 mm");
    let rapid = Toolpath::new(vec![mv(MoveKind::Rapid, (15.0, -1.0, -2.0), (15.0, 1.0, -2.0))]);
    assert_eq!(solid_hits(&rapid, &block(), &c, &LAW), vec![Warning::RapidInPart { at: 0 }]);
}
