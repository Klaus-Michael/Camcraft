//! The level-to-level transition of an outside contour on a single-ring
//! wall (M11.1 follow-up to a hand-test report, split out of
//! `wall_arc_entry.rs`): retract and re-enter by default, stay down and
//! ramp when the user picks it (`links::Links`), fall back to the retract
//! by name, and the wall arc's stand-down on tabbed levels. Every path
//! must verify silent. The shared path readers are `wall_arc_support`.
//!
//! Gate map (M11.1): covers app::commands, motion::machining2d (contour
//! wall arc, seam leads, level link, depth ladder), app::operation,
//! sim::verify, cl::cl.

mod wall_arc_support;

use camcraft_app::cl::{MoveKind, Toolpath};
use camcraft_app::geo2d::{Loop, Point2, Region};
use camcraft_app::machining2d::{contour, ContourParams, Lead, Side};
use camcraft_app::machining3d::Entry3D;
use camcraft_app::verify::{Mode, ToolGeom, VerifyContext, verify};

use wall_arc_support::{approach, fans, transitions};

fn disc() -> Region {
    let pts = (0..128)
        .map(|k| {
            let a = std::f64::consts::TAU * f64::from(k) / 128.0;
            Point2::new(30.0 * a.cos(), 30.0 * a.sin())
        })
        .collect();
    Region::new(vec![Loop::new(pts).expect("ring")]).expect("disc")
}

fn wall_params(entry: Entry3D, tabs: u32) -> ContourParams {
    ContourParams {
        tool_diameter: 10.0,
        stock_to_leave: 0.0,
        clearance_z: 40.0,
        retract_z: 30.0,
        top_z: 20.0,
        bottom_z: 5.0,
        stepdown: 5.0,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        side: Side::Outside,
        lead: Lead::Tangential { radius: 5.0 },
        tolerance: 0.01,
        tab_count: tabs,
        // Wider than the two lead arcs' reach over a tab (2 x 5): the
        // tab-gap lead crossing is a separate, pre-existing law.
        tab_width: 12.0,
        tab_height: 2.0,
        entry,
        helix_radius: 1.0,
        blend_turns: false, blend_radius: None,
        links: camcraft_app::links::Links::PLANAR,
        picks: Default::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

fn verify_wall(t: &Toolpath, region: &Region) -> Vec<camcraft_app::verify::Warning> {
    let tool = ToolGeom {
        radius: 5.0,
        nose_radius: 0.0,
        flute_len: 30.0,
        shank_radius: 5.0,
        shank_len: 40.0,
        holder_radius: 20.0,
        holder_len: 60.0,
    };
    let cx = VerifyContext {
        region,
        stock: None,
        model: None,
        tool: &tool,
        cutter: None,
        mode: Mode::Boundary,
        stock_top_z: 20.0,
        clearance_z: 40.0,
        stock_to_leave: 0.0,
        gouge_tol: 0.01,
        z_tol: 1e-6,
        finish_tol: None,
        fixtures: &[],
        spindle: None,
        ..Default::default()
    };
    verify(t, &cx)
}

#[test]
fn a_single_wall_ring_retracts_and_reenters_by_default() {
    // The default link is the documented one: lead out, lift to the
    // retract plane, move over, enter the next level by the Entry (here
    // the wall arc) - nothing stays down unless the user asks.
    let r = disc();
    let t = contour(&r, &wall_params(Entry3D::Arc, 0)).expect("contour");
    assert_eq!(verify_wall(&t, &r), Vec::new(), "{:?}", t.notes);
    let f = fans(&t);
    // #2004: Top Z 20 is the material top (the verify stock top), so the
    // ladder starts one stepdown under it.
    assert_eq!(f.len(), 3, "levels 15, 10, 5 each enter on one arc");
    // #8279: the rapid stops at the plunge height over the stock top.
    assert_eq!(approach(&t, f[0].0), ["rapid-across", "rapid-down", "plunge"]);
    let tr = transitions(&t);
    assert_eq!(tr.len(), 2, "15 -> 10 -> 5 (#2004: no air level at Z 20)");
    for (above, below, between) in &tr {
        let top = between.iter().map(|m| m.to.z).fold(f64::NEG_INFINITY, f64::max);
        assert!(top >= 30.0, "{above} -> {below}: lifts to the retract plane, got {top}");
    }
    // Every fan stands off the wall: never nearer the axis than the ring.
    for &(s, e) in &f {
        for m in &t.moves[s..e] {
            assert!(m.to.x.hypot(m.to.y) >= 35.0 - 0.01, "fan point inside the offset: {m:?}");
        }
    }
}

#[test]
fn a_single_wall_ring_stays_down_and_ramps_when_asked() {
    use camcraft_app::links::{Link, Links};
    let r = disc();
    for angle in [3.0_f64, 1.0] {
        let p = ContourParams { links: Links { level: Link::KeepDown, transition: Some(Entry3D::Ramp), ramp_angle: angle, ..Links::PLANAR }, ..wall_params(Entry3D::Arc, 0) };
        let t = contour(&r, &p).expect("contour");
        assert_eq!(verify_wall(&t, &r), Vec::new(), "{:?}", t.notes);
        // One entry from clearance; after it the tool never plunges,
        // never rapids, and never rises above the level it just cut.
        // (`fans` also counts the ramps - descending feeds that move in
        // XY - so the arc entries are the descents that leave the ring.)
        let off_ring = fans(&t)
            .into_iter()
            .filter(|&(s, e)| t.moves[s..e].iter().any(|m| (m.to.x.hypot(m.to.y) - 35.0).abs() > 0.05))
            .count();
        assert_eq!(off_ring, 1, "only the first level enters on the arc");
        let tr = transitions(&t);
        assert_eq!(tr.len(), 2, "15 -> 10 -> 5 (#2004: no air level at Z 20)");
        let tan = angle.to_radians().tan();
        for (above, below, between) in &tr {
            assert!(!between.is_empty(), "the ramp is between the levels");
            for m in between {
                assert_eq!(m.kind, MoveKind::Feed, "{above} -> {below}: stays at feed: {m:?}");
                assert!(m.from.z <= *above + 1e-9 && m.to.z <= *above + 1e-9, "never above the level cut: {m:?}");
                assert!(m.to.z >= *below - 1e-9, "never below the next level: {m:?}");
                let run = (m.to.x - m.from.x).hypot(m.to.y - m.from.y);
                let drop = m.from.z - m.to.z;
                assert!(drop <= run * tan + 1e-9, "{above} -> {below}: descends at <= {angle} deg: {m:?}");
                // On the ring itself: the center never leaves the path.
                assert!((m.to.x.hypot(m.to.y) - 35.0).abs() < 0.05, "the ramp rides the ring: {m:?}");
            }
            assert_eq!(between.last().map(|m| m.to.z), Some(*below), "the ramp lands on the level");
        }
        // The one plunge is the first entry's, in air: from the plunge
        // height (2 mm) down to the stock top (#8279).
        let plunges: Vec<_> = t.moves.iter().filter(|m| m.kind == MoveKind::Plunge).map(|m| (m.from.z, m.to.z)).collect();
        assert_eq!(plunges, [(22.0, 20.0)], "{:?}", t.notes);
    }
}

#[test]
fn the_stay_down_ramp_falls_back_to_retract_by_name() {
    use camcraft_app::links::{Link, Links};
    let r = disc();
    // Tabbed bottom level: the ramp would ride through a standing tab.
    let p = ContourParams { links: Links { level: Link::KeepDown, transition: Some(Entry3D::Ramp), ..Links::PLANAR }, ..wall_params(Entry3D::Arc, 3) };
    let t = contour(&r, &p).expect("contour");
    assert_eq!(verify_wall(&t, &r), Vec::new(), "{:?}", t.notes);
    assert!(
        t.notes.iter().any(|n| n.contains("no stay-down ramp onto Z 5.000") && n.contains("standing tab")),
        "{:?}",
        t.notes
    );
    // An angle the ring cannot hold: 0.01 deg over 5 mm wants ~130 laps.
    let p = ContourParams { links: Links { level: Link::KeepDown, transition: Some(Entry3D::Ramp), ramp_angle: 0.01, ..Links::PLANAR }, ..wall_params(Entry3D::Arc, 0) };
    let t = contour(&r, &p).expect("contour");
    assert_eq!(verify_wall(&t, &r), Vec::new(), "{:?}", t.notes);
    assert!(t.notes.iter().any(|n| n.contains("too short for a 0.0 deg ramp")), "{:?}", t.notes);
    let tr = transitions(&t);
    assert_eq!(tr.len(), 2, "15 -> 10 -> 5 (#2004: no air level at Z 20)");
    for (above, below, between) in &tr {
        let top = between.iter().map(|m| m.to.z).fold(f64::NEG_INFINITY, f64::max);
        assert!(top >= 30.0, "{above} -> {below}: the fallback retracts, got {top}");
    }
    // A nonsense angle is refused, never guessed.
    let p = ContourParams { links: Links { level: Link::KeepDown, transition: Some(Entry3D::Ramp), ramp_angle: 90.0, ..Links::PLANAR }, ..wall_params(Entry3D::Arc, 0) };
    assert!(contour(&r, &p).is_err());
}

#[test]
fn the_wall_arc_stands_down_by_name_on_tabbed_levels() {
    let r = disc();
    let t = contour(&r, &wall_params(Entry3D::Arc, 3)).expect("contour");
    assert_eq!(verify_wall(&t, &r), Vec::new(), "{:?}", t.notes);
    assert!(t.notes.iter().any(|n| n.contains("the arc stands down on tabbed levels")), "{:?}", t.notes);
    // Untabbed levels (15, 10, and the tab top at 7: #2579) still arc;
    // the tabbed bottom grazes (#2004: the air level at Z 20 is gone).
    assert_eq!(fans(&t).len(), 3);
}

#[test]
fn plunge_entry_on_the_wall_is_unchanged_by_the_arc_law() {
    // Opt-in: the same ring under Plunge walks the same planar cut, and
    // nothing about it descends on a fan.
    let r = disc();
    let plunge = contour(&r, &wall_params(Entry3D::Plunge, 0)).expect("contour");
    assert!(fans(&plunge).is_empty());
    let planar = |t: &Toolpath| -> Vec<_> {
        t.moves.iter().filter(|m| m.kind == MoveKind::Feed && m.from.z == m.to.z && m.arc.is_some()).map(|m| (m.from, m.to)).collect()
    };
    let arc = contour(&r, &wall_params(Entry3D::Arc, 0)).expect("contour");
    assert_eq!(planar(&plunge), planar(&arc), "the walked rings and leads are the same");
}
