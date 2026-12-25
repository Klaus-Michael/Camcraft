//! #4154: the law measures on hand-made toolpaths with known readings.
//! The stock is a box 40 x 20 from Z -5 to Z 0, the tool radius is 2, and
//! the cut level is Z -1. Each case reads one law and nothing else.

use super::common::law_measure::engage::{LIMIT_TOL_DEG, angle, is_over, is_over_raw};
use super::common::law_measure::{EntryKind, EntryStart, Spec, is_fallback, measure};
use camcraft_motion::cl::{ArcMove, ArcPlane, Move, MoveKind, Toolpath};
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::Point3;

const Z: f64 = -1.0;
const UP: f64 = 5.0;

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Region {
    let pts = vec![
        Point2::new(x0, y0),
        Point2::new(x1, y0),
        Point2::new(x1, y1),
        Point2::new(x0, y1),
    ];
    Region::new(vec![Loop::new(pts).expect("loop")]).expect("region")
}

fn spec() -> Spec {
    Spec::new(2.0, rect(-20.0, -10.0, 20.0, 10.0), 0.0, 90.0)
}

/// A path built move by move from a start point.
struct Path {
    at: Point3,
    path: Toolpath,
}

impl Path {
    fn at(x: f64, y: f64) -> Self {
        Path {
            at: Point3::new(x, y, UP),
            path: Toolpath::default(),
        }
    }
    fn go(mut self, kind: MoveKind, x: f64, y: f64, z: f64) -> Self {
        let to = Point3::new(x, y, z);
        let feed = (kind != MoveKind::Rapid).then_some(500.0);
        self.path.moves.push(Move::new(kind, self.at, to, feed));
        self.at = to;
        self
    }
    fn rapid(self, x: f64, y: f64, z: f64) -> Self {
        self.go(MoveKind::Rapid, x, y, z)
    }
    fn feed(self, x: f64, y: f64, z: f64) -> Self {
        self.go(MoveKind::Feed, x, y, z)
    }
    /// Down to the level at the point, as a vertical feed.
    fn plunge(self) -> Self {
        let (x, y) = (self.at.x, self.at.y);
        self.go(MoveKind::Plunge, x, y, Z)
    }
    fn lift(self) -> Self {
        let (x, y) = (self.at.x, self.at.y);
        self.rapid(x, y, UP)
    }
    fn note(mut self, n: &str) -> Self {
        self.path.notes.push(n.into());
        self
    }
}

#[test]
fn a_path_in_air_reads_nothing() {
    let p = Path::at(-30.0, -15.0).plunge().feed(-30.0, 15.0, Z).feed(30.0, 15.0, Z).path;
    let r = measure(&p, &spec()).expect("measure");
    assert_eq!(
        r.row(),
        "lifts 0 named 0 re 0 | cross 0 leave 0 | entry air 1 hole 0 col 0 solid 0 \
         (plunge 0 ramp 0 helix 0 rapid 0) | over 0 worst 0 full 0 | fallback 0"
    );
    assert_eq!(r.breaks(false), "-");
}

fn two_cuts_with_a_lift() -> Path {
    Path::at(-30.0, -15.0)
        .plunge()
        .feed(-30.0, 15.0, Z)
        .lift()
        .rapid(30.0, -15.0, UP)
        .plunge()
        .feed(30.0, 15.0, Z)
}

#[test]
fn a_lift_without_a_reason_breaks_the_link_rule() {
    let r = measure(&two_cuts_with_a_lift().path, &spec()).expect("measure");
    assert_eq!((r.lifts.count, r.named_lifts, r.re_entries), (1, 0, 1));
    assert_eq!(r.lifts.places, vec![Point2::new(-30.0, 15.0)]);
    assert_eq!(r.unnamed_lifts(), 1);
    assert_eq!(r.breaks(false), "link");
}

#[test]
fn a_lift_with_a_named_reason_is_in_the_tally() {
    let note = "link: the tool lifted to the clearance plane 1 time(s) instead of the \
                keep-down ring link - no in-plane link was proved";
    let r = measure(&two_cuts_with_a_lift().note(note).path, &spec()).expect("measure");
    assert_eq!((r.lifts.count, r.named_lifts, r.unnamed_lifts()), (1, 1, 0));
    assert!(r.fallbacks.is_empty(), "a link note is not a fallback");
    assert_eq!(r.breaks(false), "-");
}

#[test]
fn a_crossing_feed_is_read_with_its_place() {
    let p = Path::at(-40.0, -15.0)
        .plunge()
        .feed(-25.0, 15.0, Z)
        .feed(-25.0, -15.0, Z)
        .feed(-40.0, 15.0, Z)
        .path;
    let r = measure(&p, &spec()).expect("measure");
    assert_eq!(r.crossings.count, 1, "{:?}", r.crossings);
    assert_eq!(r.breaks(false), "link");
}

#[test]
fn a_feed_out_of_the_reach_is_read() {
    let mut s = spec();
    s.reach = Some(rect(-50.0, -20.0, -26.0, 20.0));
    let p = Path::at(-30.0, -15.0).plunge().feed(-30.0, 15.0, Z).feed(-22.0, 15.0, Z).path;
    let r = measure(&p, &s).expect("measure");
    assert_eq!(r.leaves.count, 1);
    assert!(r.leaves.places[0].x > -26.0);
}

#[test]
fn an_entry_in_air_and_one_into_solid() {
    let p = Path::at(-30.0, 0.0).plunge().lift().rapid(0.0, 0.0, UP).plunge().path;
    let r = measure(&p, &spec()).expect("measure");
    let starts: Vec<_> = r.entries.iter().map(|e| (e.kind, e.start)).collect();
    assert_eq!(
        starts,
        vec![
            (EntryKind::Plunge, EntryStart::Air),
            (EntryKind::Plunge, EntryStart::Solid)
        ]
    );
    assert_eq!(r.entries[1].place, Point2::new(0.0, 0.0));
    assert_eq!(r.breaks(false), "L5");
}

#[test]
fn a_ramp_and_a_helix_into_solid_are_not_plunges() {
    let mut p = Path::at(-10.0, 0.0).rapid(-10.0, 0.0, 0.5).feed(-4.0, 0.0, Z).lift();
    p = p.rapid(10.0, 0.0, 0.5);
    let helix = Move {
        arc: Some(ArcMove {
            center: Point2::new(8.0, 0.0),
            ccw: true,
            plane: ArcPlane::Xy,
        }),
        ..Move::new(MoveKind::Feed, p.at, Point3::new(10.0, 0.0, Z), Some(300.0))
    };
    p.path.moves.push(helix);
    let r = measure(&p.path, &spec()).expect("measure");
    let starts: Vec<_> = r.entries.iter().map(|e| (e.kind, e.start)).collect();
    assert_eq!(
        starts,
        vec![
            (EntryKind::Ramp, EntryStart::Solid),
            (EntryKind::Helix, EntryStart::Solid)
        ]
    );
    assert_eq!(r.breaks(false), "-");
}

#[test]
fn an_entry_in_a_hole_and_in_a_cleared_column() {
    let mut s = spec();
    s.holes = Some(rect(-13.0, -3.0, -7.0, 3.0));
    let p = Path::at(-10.0, 0.0)
        .plunge()
        .feed(-10.0, 6.0, Z)
        .lift()
        .rapid(-10.0, 5.0, UP)
        .plunge()
        .path;
    let r = measure(&p, &s).expect("measure");
    let starts: Vec<_> = r.entries.iter().map(|e| e.start).collect();
    assert_eq!(starts, vec![EntryStart::Hole, EntryStart::Column]);
}

#[test]
fn a_full_width_slot_reads_180_degrees() {
    let p = Path::at(-30.0, 0.0).plunge().feed(30.0, 0.0, Z).path;
    let r = measure(&p, &spec()).expect("measure");
    assert_eq!((r.over.count, r.full_width.count), (1, 1));
    assert!(r.worst_deg > 179.0, "worst {}", r.worst_deg);
    let at = r.full_width.places[0];
    // The first place: the centre on the stock edge, where the whole
    // front half of the rim meets the stock.
    assert!((-20.0..20.0).contains(&at.x), "the place is in the stock: {at:?}");
    assert_eq!(r.breaks(false), "L6");
    assert_eq!(r.breaks(true), "-", "a named slot cuts at full width by plan");
}

#[test]
fn a_side_cut_reads_its_engagement() {
    // The centre 1 mm outside the edge Y 10: a radial depth of 1 on a
    // radius of 2, that is acos(1 - 1/2) = 60 degrees.
    let p = Path::at(-30.0, 11.0).plunge().feed(30.0, 11.0, Z).path;
    let r = measure(&p, &spec()).expect("measure");
    assert!((55.0..70.0).contains(&r.worst_deg), "worst {}", r.worst_deg);
    assert_eq!((r.over.count, r.full_width.count), (0, 0));
}

#[test]
fn fallback_notes_are_told_from_other_notes() {
    assert!(is_fallback("entry: an axial dive on the floor instead of the helix"));
    assert!(!is_fallback("link: the tool lifted to the clearance plane 2 time(s) instead of x"));
    assert!(!is_fallback("pass start: Outside"));
}

#[test]
fn a_substituted_entry_with_no_note_breaks_law_4() {
    let mut s = spec();
    s.asked_entry = Some(EntryKind::Helix);
    let p = Path::at(0.0, 0.0).plunge().path;
    let r = measure(&p, &s).expect("measure");
    assert_eq!(r.substituted(), 1);
    assert_eq!(r.breaks(false), "L4 L5");
    let noted = Path::at(0.0, 0.0)
        .plunge()
        .note("entry: no room for the helix - an axial dive on the floor instead")
        .path;
    let r = measure(&noted, &s).expect("measure");
    assert_eq!((r.fallbacks.len(), r.breaks(false).as_str()), (1, "L5"));
}

/// A descent posted as `n` straight moves of `kind` on a circle of radius
/// `rad` round (`cx`, 0), from the angle 0 down to the level over `turn`
/// of a full turn.
fn chord_path(kind: MoveKind, cx: f64, rad: f64, n: u32, turn: f64) -> Path {
    let mut p = Path::at(cx + rad, 0.0).rapid(cx + rad, 0.0, 0.5);
    for j in 1..=n {
        let k = f64::from(j) / f64::from(n);
        let a = turn * std::f64::consts::TAU * k;
        p = p.go(kind, cx + rad * a.cos(), rad * a.sin(), 0.5 + (Z - 0.5) * k);
    }
    p
}

fn chord_descent(cx: f64, rad: f64, n: u32, turn: f64) -> Toolpath {
    chord_path(MoveKind::Plunge, cx, rad, n, turn).path
}

#[test]
fn a_helix_posted_as_chords_reads_as_a_helix_and_a_ramp_as_a_ramp() {
    // #4619, #8194: the kernel posts its helix as straight feeds on one
    // circle. A full turn of radius 2 round (8, 0), down to the level.
    let mut s = spec();
    s.asked_entry = Some(EntryKind::Helix);
    let r = measure(&chord_descent(8.0, 2.0, 24, 1.0), &s).expect("measure");
    let kinds: Vec<_> = r.entries.iter().map(|e| (e.kind, e.start)).collect();
    assert_eq!(kinds, vec![(EntryKind::Helix, EntryStart::Solid)]);
    assert_eq!((r.substituted(), r.breaks(false).as_str()), (0, "-"), "an asked helix posted as chords is no substitute");
    // A ramp that goes back and forth on a line is a ramp: it breaks L4
    // with no fallback note.
    let ramp = Path::at(-10.0, 0.0).rapid(-10.0, 0.0, 0.5).go(MoveKind::Plunge, -4.0, 0.0, -0.25).go(MoveKind::Plunge, -10.0, 0.0, Z).path;
    let r = measure(&ramp, &s).expect("measure");
    assert_eq!(r.entries.iter().map(|e| e.kind).collect::<Vec<_>>(), vec![EntryKind::Ramp]);
    assert_eq!(r.substituted(), 1);
    // A ramp along a circular wall wider than the tool (radius 6 against
    // the tool radius 2) is a ramp, not a helix.
    let r = measure(&chord_descent(6.0, 6.0, 12, 0.25), &s).expect("measure");
    assert_eq!(r.entries.iter().map(|e| e.kind).collect::<Vec<_>>(), vec![EntryKind::Ramp]);
    assert_eq!(r.substituted(), 1);
}

#[test]
fn a_chord_helix_is_read_at_each_close_and_only_from_a_ramp_on_one_circle() {
    let mut s = spec();
    s.asked_entry = Some(EntryKind::Helix);
    let kinds = |path: &Toolpath| measure(path, &s).expect("measure").entries.iter().map(|e| e.kind).collect::<Vec<_>>();
    // A chord helix followed by a cut at the level closes in the walk,
    // not at its end: it is a helix there too.
    assert_eq!(kinds(&chord_path(MoveKind::Plunge, 8.0, 2.0, 24, 1.0).feed(0.0, 0.0, Z).path), vec![EntryKind::Helix]);
    // A ring whose three spanning points lie on a circle of radius 2, but
    // whose fourth point lies off it, is not one circle: a ramp.
    let ring = Path::at(10.0, 0.0).rapid(10.0, 0.0, 0.5).go(MoveKind::Plunge, 8.0, 2.0, 0.0).go(MoveKind::Plunge, 6.0, 0.0, -0.4);
    assert_eq!(kinds(&ring.go(MoveKind::Plunge, 8.0, -1.0, -0.7).go(MoveKind::Plunge, 10.0, 0.0, Z).path), vec![EntryKind::Ramp]);
    // A rapid descent on a small circle stays a rapid: only a ramp is read
    // as a chord helix.
    assert_eq!(kinds(&chord_path(MoveKind::Rapid, 8.0, 2.0, 24, 1.0).path), vec![EntryKind::Rapid]);
}

/// `x` moved by `k` ulps (up or down), for a finite `x >= 0`.
fn ulps(x: f64, k: i64) -> f64 {
    let bits = i64::try_from(x.to_bits()).unwrap_or(0).saturating_add(k).max(0);
    f64::from_bits(u64::try_from(bits).unwrap_or(0))
}

#[test]
fn the_over_count_is_the_same_when_the_load_moves_by_a_few_ulps() {
    // #4606: the rim meter gives ae = r (1 - cos theta) with theta a whole
    // number of 2.5-degree steps. A different libm or an FMA moves ae and
    // the acos of the measure by a few ulps. The angle and the over
    // decision must not move: they snap to the step and use a stated
    // tolerance at the limit.
    let r = 2.0;
    let mut raw_flips = 0;
    for n in 0..=72_u32 {
        let exact = f64::from(n) * 2.5;
        let theta = f64::from(n) * std::f64::consts::PI / 72.0;
        // Three ways to the same ae: plain, fused (FMA-sized error) and a
        // relative error of a few parts in 1e16.
        let plain = r * (1.0 - theta.cos());
        let fused = (-theta.cos()).mul_add(r, r);
        let mut aes = vec![plain, fused, plain * (1.0 + 4e-16), plain * (1.0 - 4e-16)];
        aes.extend((-8..=8).map(|k| ulps(plain, k)));
        for ae in aes {
            let deg = angle(ae, r);
            assert_eq!(deg, exact, "n {n}: ae {ae:e} reads {deg}, not {exact}");
            for limit in [0.0, 30.0, 45.0, 60.0, 90.0, 120.0] {
                assert_eq!(is_over(deg, limit), exact > limit + 2.5 + LIMIT_TOL_DEG, "n {n} limit {limit}");
                // The old compare on the raw angle: it flips at the cap.
                let raw = (1.0 - ae / r).clamp(-1.0, 1.0).acos().to_degrees();
                if (raw > limit + 2.5) != (exact > limit + 2.5) {
                    raw_flips += 1;
                }
            }
        }
        // An angle moved by a nano-degree at the cap is at the cap.
        for limit in [45.0, 90.0] {
            let cap = limit + 2.5;
            assert!(!is_over(cap + 1e-9, limit) && !is_over(cap - 1e-9, limit), "limit {limit}");
            assert!(is_over(cap + 2.5, limit), "limit {limit}");
        }
    }
    // The perturbations reach the cap: without the snap the count moves.
    assert!(raw_flips > 0, "the perturbations do not reach the cap");
}

#[test]
fn the_walk_decides_over_on_the_snapped_angle() {
    // #4606, review of PR #5252: the walk reads the raw worst angle of a
    // feed and must snap it before the over compare. A raw angle a few ulps
    // under the step 75 snaps to 75 and is over a limit whose cap is just
    // under 75. The raw compare reads it as not over.
    let limit = 72.499_998_999_999_99;
    for k in 1..=4 {
        let raw = ulps(75.0, -k);
        assert!(!is_over(raw, limit), "k {k}: the case must split raw from snapped");
        assert!(is_over_raw(raw, limit), "k {k}: raw {raw} snaps to 75, over {limit}");
    }
    // Far from the cap the snap still decides: 74 snaps to 75, 73.6 to 72.5.
    assert!(is_over_raw(74.0, 72.0) && !is_over(74.0, 72.0));
    assert!(!is_over_raw(73.6, 70.5) && is_over(73.6, 70.5));
    // The walk uses the same decision on its own worst angle. Side cuts
    // with the centre from 8 to 12 mm off the axis read the steps from 155
    // down to 25 degrees. Many raw angles are a few ulps off the step (on
    // m3 and on Linux, for example 75 at Y 10.55). For each such cut, the
    // limits put the cap a few ulps around the snapped angle, so that some
    // of them fall between the raw and the snapped angle.
    let mut splits = 0;
    for i in 0..=80 {
        let y = 8.0 + f64::from(i) * 0.05;
        let p = Path::at(-30.0, y).plunge().feed(30.0, y, Z).path;
        let worst = measure(&p, &spec()).expect("measure").worst_deg;
        let snapped = (worst / 2.5).round() * 2.5;
        if worst == snapped {
            continue;
        }
        for k in -8..=8 {
            let limit = ulps(snapped - 2.5 - LIMIT_TOL_DEG, k);
            let mut s = spec();
            s.limit_deg = limit;
            let r = measure(&p, &s).expect("measure");
            let want = is_over_raw(worst, limit);
            assert_eq!(r.over.count, usize::from(want), "y {y}: worst {worst} limit {limit}");
            if want != is_over(worst, limit) {
                splits += 1;
            }
        }
    }
    // Some caps fall between the raw and the snapped angle: a walk that
    // compares the raw angle reads a different over count there.
    assert!(splits > 0, "no cap falls between a raw and a snapped angle");
}
