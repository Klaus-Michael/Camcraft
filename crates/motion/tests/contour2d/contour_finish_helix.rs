//! Provenance: issue #7158 - an inside 2D Contour with a helix entry and
//! the finish sequence (rough, finishing and spring bands) on a small
//! hexagon pocket with round corners. A later band placed its helix on its
//! own room's circle, which crossed the helix of an earlier band at a
//! shared depth, and the verifier held the post. Pinned on a synthetic
//! hexagon. Issue #7587 - the later bands then flew that helix again in
//! air and dived at their pass start; pinned on the issue's slot shape.
//! Gate map: covers camcraft_motion::machining2d (contour_finish,
//! contour_bore, contour_band_column, start_plane),
//! camcraft_motion::verify (crossing).

use camcraft_motion::cl::{Move, MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::links::{Link, Links};
use camcraft_motion::machining2d::{ContourFinish, ContourParams, Lead, Side, contour_finish_bands};
use camcraft_motion::verify::{Mode, ToolGeom, VerifyContext, Warning, crossed_pairs, verify};

/// A hexagon `af` across the flats with corner radius `rc`, centred on
/// the origin, each corner a 12-chord arc.
fn hexagon(af: f64, rc: f64) -> Region {
    let apothem = af / 2.0;
    let to_corner = (apothem - rc) / 30f64.to_radians().cos();
    let mut pts = Vec::new();
    for v in 0..6 {
        let va = f64::from(v) * 60f64.to_radians();
        let (cx, cy) = (to_corner * va.cos(), to_corner * va.sin());
        for k in 0..=12 {
            let a = va - 30f64.to_radians() + 60f64.to_radians() * f64::from(k) / 12.0;
            pts.push(Point2::new(cx + rc * a.cos(), cy + rc * a.sin()));
        }
    }
    Region::new(vec![Loop::new(pts).expect("loop")]).expect("hexagon")
}

/// A circle of radius `r` on the origin, 96 chords.
fn round(r: f64) -> Region {
    let pts = (0..96).map(|k| {
        let a = std::f64::consts::TAU * f64::from(k) / 96.0;
        Point2::new(r * a.cos(), r * a.sin())
    });
    Region::new(vec![Loop::new(pts.collect()).expect("loop")]).expect("circle")
}

/// The issue's operation: a 6.35 mm bull nose, an inside contour with a
/// 1.27 mm helix entry and an 8 mm linear lead, 3.175 mm stepdown over the
/// pocket's depth plus the faced stock (two levels), retract level links.
fn params(level: Link) -> ContourParams {
    ContourParams {
        tool_diameter: 6.35,
        stock_to_leave: 0.0,
        clearance_z: 15.0,
        retract_z: 5.0,
        top_z: 0.508,
        bottom_z: -3.175,
        stepdown: 3.175,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        side: Side::Inside,
        lead: Lead::Linear { length: 8.0 },
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: Entry3D::Helix,
        helix_radius: 1.27,
        blend_turns: false,
        blend_radius: None,
        links: Links { level, ..Links::PLANAR },
        picks: Default::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

const FINISH: ContourFinish = ContourFinish { allowance: 0.127, passes: 1, spring_passes: 1 };

fn dump(t: &Toolpath) -> String {
    let mut s = String::new();
    for (i, m) in t.moves.iter().enumerate() {
        s += &format!(
            "\n#{i} {:?} ({:.3}, {:.3}, {:.3}) -> ({:.3}, {:.3}, {:.3}){}",
            m.kind,
            m.from.x,
            m.from.y,
            m.from.z,
            m.to.x,
            m.to.y,
            m.to.z,
            m.arc.map(|a| format!(" arc c=({:.3}, {:.3})", a.center.x, a.center.y)).unwrap_or_default()
        );
    }
    s
}

/// The crossings and gouges the verifier finds on the bands of `p` in
/// `region` (the issue's tool and the boundary mode).
fn findings(region: &Region, p: &ContourParams) -> (Toolpath, Vec<[usize; 2]>, Vec<Warning>) {
    let t = contour_finish_bands(region, None, p, &FINISH, None).expect("bands");
    let pairs = crossed_pairs(&t, 0.01);
    let tool = ToolGeom {
        radius: 3.175,
        nose_radius: 0.0762,
        flute_len: 15.0,
        shank_radius: 3.175,
        shank_len: 10.0,
        holder_radius: 20.0,
        holder_len: 30.0,
    };
    let cx = VerifyContext {
        region,
        tool: &tool,
        mode: Mode::Boundary,
        stock_top_z: p.top_z,
        clearance_z: p.clearance_z,
        gouge_tol: 0.01,
        z_tol: 0.05,
        ..VerifyContext::default()
    };
    let bad = verify(&t, &cx).into_iter().filter(|w| matches!(w, Warning::Crossing { .. } | Warning::Gouge { .. })).collect();
    (t, pairs, bad)
}

/// The descents that start a helix: a descending arc after a move that
/// is not one.
fn helix_starts(t: &Toolpath) -> usize {
    let helix = |m: &Move| m.kind == MoveKind::Feed && m.arc.is_some() && m.to.z < m.from.z;
    t.moves.windows(2).filter(|w| helix(&w[1]) && !helix(&w[0])).count()
}

/// #7158: on the issue's hexagon the conventional cut put the finishing
/// and spring bands' helices on a circle that crossed the rough band's
/// helix at a shared depth (`feed moves 2 and 45 cross` and so on), and
/// the verifier held the post. Each later band now flies an orbit that
/// crosses no feed of an earlier band, on one level and on two, with
/// retract or clearance level links, climb or conventional, at the default
/// plunge height and at a low one. #7587: every level of the rough band
/// enters by its helix, and every level of a later band goes down in a
/// column an earlier band cut on it (no helix in air, no second dive).
#[test]
fn a_finished_hexagon_bore_with_a_helix_entry_has_no_crossing() {
    for level in [Link::Retract, Link::Clearance] {
        for (top, stepdown, levels) in [(0.0, 3.175, 1), (0.508, 3.175, 2), (0.0, 1.5875, 2)] {
            for plunge_height in [2.0, 0.5] {
                for climb in [false, true] {
                    let mut p = params(level);
                    (p.top_z, p.stepdown, p.climb) = (top, stepdown, climb);
                    p.links.approach.plunge_height = plunge_height;
                    let what = format!("{level:?}, top {top}, stepdown {stepdown}, plunge height {plunge_height}, climb {climb}");
                    let (t, pairs, bad) = findings(&hexagon(12.7, 3.81), &p);
                    assert!(pairs.is_empty() && bad.is_empty(), "{what}: crossings {pairs:?}, {bad:?}\nnotes {:?}{}", t.notes, dump(&t));
                    let starts = helix_starts(&t);
                    assert_eq!(starts, levels, "{what}: the rough band enters each level by its helix: {:?}{}", t.notes, dump(&t));
                    let opened = opened_plunges(&t);
                    assert_eq!(opened, 2 * levels, "{what}: each later band goes down in an opened column: {:?}{}", t.notes, dump(&t));
                }
            }
        }
    }
}

/// The round twin of the issue stays clean (it was clean before #7158).
#[test]
fn a_finished_round_bore_with_a_helix_entry_has_no_crossing() {
    let (t, pairs, bad) = findings(&round(7.62), &params(Link::Retract));
    assert!(pairs.is_empty() && bad.is_empty(), "crossings {pairs:?}, {bad:?}\nnotes {:?}{}", t.notes, dump(&t));
}

/// A convex polygon of `corners` (counter-clockwise arc centres), each
/// corner an arc of radius `rc` in 10 chords.
fn rounded(corners: &[(f64, f64)], rc: f64) -> Region {
    let n = corners.len();
    let mut pts = Vec::new();
    for i in 0..n {
        let (p, c, q) = (corners[(i + n - 1) % n], corners[i], corners[(i + 1) % n]);
        let a0 = (c.1 - p.1).atan2(c.0 - p.0) - std::f64::consts::FRAC_PI_2;
        let mut a1 = (q.1 - c.1).atan2(q.0 - c.0) - std::f64::consts::FRAC_PI_2;
        if a1 < a0 {
            a1 += std::f64::consts::TAU;
        }
        for k in 0..=10 {
            let a = a0 + (a1 - a0) * f64::from(k) / 10.0;
            pts.push(Point2::new(c.0 + rc * a.cos(), c.1 + rc * a.sin()));
        }
    }
    Region::new(vec![Loop::new(pts).expect("loop")]).expect("polygon")
}

/// A round-ended slot `len` long and `w` wide on the origin (the issue's
/// 22 x 9.5 mm slot), each end a 24-chord half circle.
fn slot(len: f64, w: f64) -> Region {
    let (r, hx) = (w / 2.0, (len - w) / 2.0);
    let mut pts = Vec::new();
    for (cx, a0) in [(hx, -std::f64::consts::FRAC_PI_2), (-hx, std::f64::consts::FRAC_PI_2)] {
        for k in 0..=24 {
            let a = a0 + std::f64::consts::PI * f64::from(k) / 24.0;
            pts.push(Point2::new(cx + r * a.cos(), r * a.sin()));
        }
    }
    Region::new(vec![Loop::new(pts).expect("loop")]).expect("slot")
}

/// The distance from `q` to the nearest chord of a feed of `done` cut on
/// the plane `z` (infinite where none is).
fn off_level_cut(done: &[Move], q: Point2, z: f64) -> f64 {
    let seg = |a: Point2, b: Point2| {
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let l2 = dx * dx + dy * dy;
        let t = if l2 > 0.0 { (((q.x - a.x) * dx + (q.y - a.y) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
        (a.x + dx * t - q.x).hypot(a.y + dy * t - q.y)
    };
    done.iter()
        .filter(|m| m.kind == MoveKind::Feed && (m.from.z - z).abs() < 1e-9 && (m.to.z - z).abs() < 1e-9)
        .flat_map(|m| m.chords(0.001))
        .map(|(a, b)| seg(a, b))
        .fold(f64::INFINITY, f64::min)
}

/// The plunges of `t`; each must stand on a feed that an earlier move cut
/// on its own floor (its column is open), and a cut on that floor follows.
fn opened_plunges(t: &Toolpath) -> usize {
    let what = || format!("notes {:?}{}", t.notes, dump(t));
    let plunges: Vec<usize> = (0..t.moves.len()).filter(|&i| t.moves[i].kind == MoveKind::Plunge).collect();
    for &i in &plunges {
        let z = t.moves[i].to.z;
        let at = Point2::new(t.moves[i].to.x, t.moves[i].to.y);
        let off = off_level_cut(&t.moves[..i], at, z);
        assert!(off <= 1e-5, "plunge #{i} at {at:?} is {off} mm off every earlier cut on Z{z}: {}", what());
        let next = t.moves.get(i + 1).filter(|n| n.kind == MoveKind::Feed && n.from.z == z && n.to.z == z);
        assert!(next.is_some(), "plunge #{i} is not followed by a cut on its floor: {}", what());
    }
    plunges.len()
}

/// #7587: on the issue's slot (22 x 9.5 mm, 4.318 mm deep, two levels) and
/// on the #7158 hexagon, the finishing and spring bands flew the rough
/// band's helix again in air, then retracted and fed straight down at
/// their pass start ("a second dive at the pass start"), the allowance
/// taken by the side of the tool. Each later band now goes down in a
/// column that an earlier band cut on that level and feeds out to its pass
/// start at depth (or, on a pass the band before cut, at the start): only
/// the rough band helixes, and the path crosses and gouges nothing.
#[test]
fn a_later_finish_band_enters_in_an_opened_column_not_an_air_helix_or_a_second_dive() {
    let mut p = params(Link::Retract);
    (p.top_z, p.bottom_z, p.stepdown) = (0.0, -4.318, 3.81);
    for (name, region) in [("slot", slot(22.0, 9.525)), ("hexagon", hexagon(12.7, 3.81))] {
        let (t, pairs, bad) = findings(&region, &p);
        let what = format!("{name}: notes {:?}{}", t.notes, dump(&t));
        assert!(pairs.is_empty() && bad.is_empty(), "{name}: crossings {pairs:?}, {bad:?}\n{what}");
        assert!(!t.notes.iter().any(|n| n.contains("second dive")), "{what}");
        assert_eq!(helices(&t).len(), 2, "only the rough band helixes, once on each level: {what}");
        assert_eq!(opened_plunges(&t), 4, "the two later bands go down once on each level: {what}");
    }
}

/// Each helix of `t`: its centre, its start and its floor.
fn helices(t: &Toolpath) -> Vec<(Point2, f64, f64)> {
    let mut out: Vec<(Point2, f64, f64)> = Vec::new();
    let mut on = false;
    for m in &t.moves {
        let Some(a) = m.arc.filter(|_| m.kind == MoveKind::Feed && m.to.z < m.from.z) else {
            on = false;
            continue;
        };
        match out.last_mut().filter(|h| on && h.0 == a.center) {
            Some(h) => h.2 = m.to.z,
            None => out.push((a.center, m.from.z, m.to.z)),
        }
        on = true;
    }
    out
}

/// #7158: a lower level's helix starts at the plunge height over the plane
/// above, so it stands only where an earlier helix on the same circle went
/// down to that plane: the core inside the ring still stands to the top of
/// the cut. On both shapes a site at the lead start crosses an earlier band
/// at the depth of some levels only. A choice made again for each level
/// moved a lower level of a spring band onto an unopened column (shape 1:
/// level 4 at Z-5, 27 % of the disc in stock 5 mm higher), and `verify` did
/// not name it. A choice that keeps the first site crosses the earlier band.
/// Since #7587 only the rough band helixes here; the pins of the helix
/// columns and of the crossings stay.
#[test]
fn each_level_of_a_band_takes_the_same_helix_site_and_crosses_no_earlier_band() {
    let sheared = [
        (-5.895538542251894, -13.963879512633309),
        (5.895538542251894, -5.895538542251894),
        (13.963879512633309, 5.895538542251894),
        (-5.895538542251894, 5.895538542251894),
    ];
    let (w, h) = (10.999179112046278, 6.83721914134022);
    let mut one = params(Link::Retract);
    (one.stock_to_leave, one.top_z, one.bottom_z, one.stepdown) = (0.1, 0.0, -7.016828367307963, 1.7678526922999982);
    (one.helix_radius, one.lead) = (2.01091107718116, Lead::Linear { length: 4.771284766662255 });
    one.links.approach.plunge_height = 0.3;
    let mut two = params(Link::Retract);
    (two.tool_diameter, two.top_z, two.bottom_z, two.stepdown) = (6.0, 0.0, -8.988722614026658, 2.5966693328973935);
    (two.helix_radius, two.lead) = (2.224942891342805, Lead::None);
    two.links.approach.plunge_height = 0.5;
    let cases = [
        (rounded(&sheared, 5.878004319479541), one, ContourFinish { allowance: 1.0, passes: 1, spring_passes: 2 }, 4),
        (rounded(&[(-w, -h), (w, -h), (w, h), (-w, h)], 4.15222598998269), two, ContourFinish { allowance: 1.0, passes: 2, spring_passes: 1 }, 4),
    ];
    for (k, (region, p, finish, levels)) in cases.iter().enumerate() {
        let t = contour_finish_bands(region, None, p, finish, None).expect("bands");
        let hs = helices(&t);
        // #7587: the rough band helixes on each level; each later band goes
        // down in a column an earlier band cut on that level.
        assert_eq!(hs.len(), *levels, "shape {}: the rough band enters each level by its helix: {hs:?} {:?}", k + 1, t.notes);
        assert_eq!(opened_plunges(&t), 3 * levels, "shape {}: each later band goes down in an opened column: {:?}", k + 1, t.notes);
        for (i, (c, top, _)) in hs.iter().enumerate().filter(|(_, h)| h.1 < p.top_z) {
            let floor = top - p.links.approach.plunge_height;
            assert!(
                hs[..i].iter().any(|(g, _, bottom)| g == c && *bottom <= floor + 1e-6),
                "shape {}: helix {i} at {c:?} starts at Z{top:.3} in a column that no earlier helix opened to Z{floor:.3}: {hs:?}",
                k + 1
            );
        }
        let pairs = crossed_pairs(&t, 0.01);
        assert!(pairs.is_empty(), "shape {}: crossings {pairs:?}: {hs:?}", k + 1);
    }
}
