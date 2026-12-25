//! #4629: the exit lead-out and each stretch of a descent at the depth of
//! the level cross no cut, no stay-down link and no lead of the level; a
//! helix above the level is not held to it.

use super::common::curve;
use super::entry_stage::{band, edge_ring, p, pocket, pocket_ring, ring, stage};
use super::standins::square_area;
use camcraft_geometry::geo2d::segments_cross;
use camcraft_pathkernel::entry::{
    Area, DESCENT_CROSSES, Entry, EntryChoice, EntryKind, EntryPlanner, Exit, Hole, LEAD_OUT_CROSSES, NO_SAFE_ENTRY, Proof,
};
use camcraft_pathkernel::guide::Family;
use camcraft_pathkernel::link::Level;
use camcraft_pathkernel::plan::Cut;
use camcraft_pathkernel::{KernelRegion, PlanePoint, Point2, Positive, Refusal, Region, Stage, Verdict};

pub(super) fn choice(k: EntryKind) -> EntryChoice {
    EntryChoice::new(k, 1.0, vec![]).unwrap()
}

fn open(xy: &[(f64, f64)]) -> Cut {
    Cut::new(curve(xy, false, 0, Family::Row), None).unwrap()
}

pub(super) fn done(v: Verdict<Entry>) -> (Entry, Vec<String>) {
    match v {
        Verdict::Done { out, notes, .. } => (out, notes.iter().map(|n| n.text().to_owned()).collect()),
        other => panic!("the entry stage gives only done verdicts: {other:?}"),
    }
}

/// True when a segment of `a` crosses a segment of `b` properly.
pub(super) fn cross(a: &[Point2], b: &[Point2]) -> bool {
    a.windows(2).any(|s| b.windows(2).any(|t| segments_cross(s[0], s[1], t[0], t[1])))
}

/// A short stroke across the middle of `path`, normal to it.
fn across_path(path: &[Point2]) -> Vec<Point2> {
    let mid = path.len() / 2;
    let (a, b) = (path[mid.saturating_sub(1)], path[mid]);
    let (m, d) = (p(0.5 * (a.x + b.x), 0.5 * (a.y + b.y)), p(b.x - a.x, b.y - a.y));
    let len = d.x.hypot(d.y);
    let n = p(-d.y / len, d.x / len);
    vec![p(m.x - 2.0 * n.x, m.y - 2.0 * n.y), p(m.x + 2.0 * n.x, m.y + 2.0 * n.y)]
}

/// The path in the plane of the entry lead of `e`, empty if it has none.
pub(super) fn entry_lead_path(e: &Entry) -> Vec<Point2> {
    e.lead().map(|l| l.pts().iter().map(|q| q.at()).collect()).unwrap_or_default()
}

/// The path in the plane of the lead-out of `x`, empty if it has none.
pub(super) fn lead_out_path(x: &Exit) -> Vec<Point2> {
    x.lead_out().map(|l| l.iter().map(|q| q.at()).collect()).unwrap_or_default()
}

/// The path in the plane of the descent of `e`, from the end of its
/// approach.
fn descent_xy(e: &Entry) -> Vec<Point2> {
    e.approach().last().into_iter().chain(e.descent()).map(|q| q.at()).collect()
}

/// A stroke from the centre of the helix of `e` out across its circle, on
/// the side away from the cut start.
fn across_helix(e: &Entry) -> Vec<Point2> {
    let ring = descent_xy(e);
    let (lo, hi) = ring.iter().fold((p(f64::MAX, f64::MAX), p(f64::MIN, f64::MIN)), |(l, h), q| {
        (p(l.x.min(q.x), l.y.min(q.y)), p(h.x.max(q.x), h.y.max(q.y)))
    });
    let c = p(0.5 * (lo.x + hi.x), 0.5 * (lo.y + hi.y));
    // Off the centre line, so that the stroke misses the chord ends there.
    let y = c.y + 0.3 * (hi.y - c.y);
    vec![p(c.x + 0.1, y), p(hi.x + 2.0, y)]
}

/// An entry planner that does not read the level: the stage's own entry and
/// exit.
struct Blind;

impl EntryPlanner for Blind {
    fn entry(&self, first: &Cut, r: &KernelRegion, cleared: &Region, e: &EntryChoice) -> Result<Verdict<Entry>, Refusal> {
        stage().entry(first, r, cleared, e)
    }
    fn exit(&self, last: &Cut, r: &KernelRegion, cleared: &Region) -> Result<Exit, Refusal> {
        stage().exit(last, r, cleared)
    }
}

/// An entry planner whose descent ends with a feed at the depth of the
/// level: a ramp from 2 mm above down to `(10, 13)`, then along `x = 10`
/// to the start of the cut at `(10, 10)`. It does not read the level.
struct FlatTail(EntryKind);

impl EntryPlanner for FlatTail {
    fn entry(&self, first: &Cut, r: &KernelRegion, _cleared: &Region, e: &EntryChoice) -> Result<Verdict<Entry>, Refusal> {
        let tool = r.planar().map(|q| q.tool()).ok_or_else(|| Refusal::new(Stage::Entry, "planar only"))?;
        let at = first.curve().pts()[0];
        let proof = Proof::IntoMaterial { area: Area::new(square_area(p(0.0, 0.0), 40.0)?)?, angle_or_pitch: Positive::new(Stage::Entry, 5.0)? };
        let d = at.depth();
        let descent = vec![PlanePoint::new(p(13.0, 13.0), d + 1.0)?, PlanePoint::new(p(10.0, 13.0), d)?, at];
        Entry::new(self.0, vec![PlanePoint::new(p(16.0, 13.0), d + 2.0)?], descent, proof, e, tool).map(Verdict::done)
    }
    fn exit(&self, last: &Cut, r: &KernelRegion, cleared: &Region) -> Result<Exit, Refusal> {
        stage().exit(last, r, cleared)
    }
}

#[test]
fn a_helix_above_its_level_is_not_refused_for_a_cut_under_it() {
    // The crossing law holds feeds at one depth: a helical descent that turns
    // above the level (with no flat lead at depth) is not refused for a cut
    // under its circle.
    let r = pocket(40.0, 40.0, false);
    let to = pocket_ring();
    let asked = choice(EntryKind::Helix);
    let free = done(stage().entry(&to, &r, &Region::empty(), &asked).unwrap()).0;
    let stroke = across_helix(&free);
    assert!(cross(&descent_xy(&free), &stroke), "the stroke runs under the helical descent");
    struct HelixNoLead(Entry);
    impl EntryPlanner for HelixNoLead {
        fn entry(&self, _f: &Cut, _r: &KernelRegion, _c: &Region, _e: &EntryChoice) -> Result<Verdict<Entry>, Refusal> {
            Ok(Verdict::done(self.0.clone()))
        }
        fn exit(&self, last: &Cut, r: &KernelRegion, cleared: &Region) -> Result<Exit, Refusal> {
            stage().exit(last, r, cleared)
        }
    }
    let no_lead = Entry::new(
        EntryKind::Helix,
        free.approach().to_vec(),
        free.descent().to_vec(),
        free.proof().clone(),
        &asked,
        r.planar().unwrap().tool(),
    )
    .unwrap();
    let planned = [to.clone(), open(&[(stroke[0].x, stroke[0].y), (stroke[1].x, stroke[1].y)])];
    let (e, notes) = done(HelixNoLead(no_lead.clone()).entry_in_level(&to, &r, &Region::empty(), &asked, Level::new(&[], &planned)).unwrap());
    assert_eq!(e, no_lead, "the above-level helix without a flat lead is kept");
    assert!(!notes.iter().any(|n| n.contains(DESCENT_CROSSES)), "no false refusal: {notes:?}");
}

#[test]
fn a_helix_flat_circle_never_crosses_a_move_of_its_level() {
    let r = pocket(40.0, 40.0, false);
    let to = pocket_ring();
    let asked = choice(EntryKind::Helix);
    let free = done(stage().entry(&to, &r, &Region::empty(), &asked).unwrap()).0;
    assert_eq!(free.kind(), EntryKind::Helix);
    let free_lead = entry_lead_path(&free);
    assert!(free_lead.len() >= 2, "the helix has a flat circle lead at level depth");
    let stroke1 = across_path(&free_lead);
    assert!(cross(&free_lead, &stroke1), "stroke1 crosses the first-hand flat circle");
    let cut1 = open(&[(stroke1[0].x, stroke1[0].y), (stroke1[1].x, stroke1[1].y)]);

    // When the first hand's flat circle crosses a move of the level, the stage
    // takes the clear opposite hand and never returns a crossing lead.
    let (other, _) = done(stage().entry_in_level(&to, &r, &Region::empty(), &asked, Level::new(&[], &[to.clone(), cut1.clone()])).unwrap());
    assert_eq!(other.kind(), EntryKind::Helix);
    let other_lead = entry_lead_path(&other);
    assert!(!cross(&other_lead, &stroke1), "the chosen helix flat circle crosses no move of the level");

    // When both hands cross moves of the level, an asked helix refuses by name
    // (never falls back to a ramp).
    let stroke2 = across_path(&other_lead);
    assert!(cross(&other_lead, &stroke2), "stroke2 crosses the second-hand flat circle");
    let cut2 = open(&[(stroke2[0].x, stroke2[0].y), (stroke2[1].x, stroke2[1].y)]);
    let refused = stage().entry_in_level(&to, &r, &Region::empty(), &asked, Level::new(&[], &[to.clone(), cut1, cut2])).unwrap_err();
    assert_eq!(refused.reason(), DESCENT_CROSSES);

    // A non-level-reading planner whose helix flat circle crosses a cut ALREADY MADE is also held to the law.
    let made_cut = open(&[(stroke1[0].x, stroke1[0].y), (stroke1[1].x, stroke1[1].y)]);
    let refused = Blind
        .entry_in_level(&to, &r, &Region::empty(), &asked, Level::new(std::slice::from_ref(&made_cut), &[]))
        .unwrap_err();
    assert_eq!(refused.reason(), DESCENT_CROSSES);
}

#[test]
fn an_entry_lead_never_crosses_a_move_of_its_level() {
    // 1. ArcLead: skips a crossing arc lead and takes a clear hand or refuses.
    let band_r = band(Region::empty());
    let last = edge_ring();
    let free_air = done(stage().entry(&last, &band_r, &Region::empty(), &choice(EntryKind::ArcLead)).unwrap()).0;
    let air_lead = entry_lead_path(&free_air);
    assert!(air_lead.len() >= 2);
    let stroke = across_path(&air_lead);
    assert!(cross(&air_lead, &stroke));
    let (e, _) = done(
        stage()
            .entry_in_level(
                &last,
                &band_r,
                &Region::empty(),
                &choice(EntryKind::ArcLead),
                Level::new(&[], std::slice::from_ref(&last)).with_links(std::slice::from_ref(&stroke)),
            )
            .unwrap(),
    );
    assert!(!cross(&entry_lead_path(&e), &stroke), "the arc lead crosses no move of its level");
    let stroke2 = across_path(&entry_lead_path(&e));
    let both = vec![stroke.clone(), stroke2];
    let refused = stage()
        .entry_in_level(
            &last,
            &band_r,
            &Region::empty(),
            &choice(EntryKind::ArcLead),
            Level::new(&[], std::slice::from_ref(&last)).with_links(&both),
        )
        .unwrap_err();
    assert_eq!(refused.reason(), NO_SAFE_ENTRY);

    // 2. Predrilled: skips a hole whose straight lead crosses and takes the clear hole.
    let pocket_r = pocket(40.0, 40.0, false);
    let to = pocket_ring();
    let near_hole = Hole::new(p(20.0, 10.0), 4.0).unwrap();
    let clear_hole = Hole::new(p(10.0, 22.0), 4.0).unwrap();
    let holes_choice = EntryChoice::new(EntryKind::Predrilled, 1.0, vec![near_hole, clear_hole]).unwrap();
    let barrier = vec![p(15.0, 8.0), p(15.0, 12.0)];
    let (picked, _) = done(
        stage()
            .entry_in_level(
                &to,
                &pocket_r,
                &Region::empty(),
                &holes_choice,
                Level::new(&[], std::slice::from_ref(&to)).with_links(std::slice::from_ref(&barrier)),
            )
            .unwrap(),
    );
    assert_eq!(picked.proof(), &Proof::InHole(clear_hole), "skipped the hole with a crossing lead");
    assert!(!cross(&entry_lead_path(&picked), &barrier));

    // A non-level-reading planner returning a crossing hole lead is refused by the trait default.
    let single_hole = EntryChoice::new(EntryKind::Predrilled, 1.0, vec![near_hole]).unwrap();
    let planned_to = std::slice::from_ref(&to);
    let refused = Blind
        .entry_in_level(&to, &pocket_r, &Region::empty(), &single_hole, Level::new(&[], planned_to).with_links(std::slice::from_ref(&barrier)))
        .unwrap_err();
    assert_eq!(refused.reason(), DESCENT_CROSSES);

    // 3. ClearedColumn: skips a crossing corner lead and takes a clear corner.
    let cleared = square_area(p(20.0, 15.0), 16.0).unwrap();
    let free_col = done(stage().entry(&to, &pocket_r, &cleared, &choice(EntryKind::ClearedColumn)).unwrap()).0;
    let col_stroke = across_path(&entry_lead_path(&free_col));
    assert!(cross(&entry_lead_path(&free_col), &col_stroke));
    let (picked_col, _) = done(
        stage()
            .entry_in_level(
                &to,
                &pocket_r,
                &cleared,
                &choice(EntryKind::ClearedColumn),
                Level::new(&[], planned_to).with_links(std::slice::from_ref(&col_stroke)),
            )
            .unwrap(),
    );
    assert_eq!(picked_col.kind(), EntryKind::ClearedColumn);
    assert!(!cross(&entry_lead_path(&picked_col), &col_stroke));
}

#[test]
fn a_feed_passing_through_a_level_vertex_is_refused() {
    // Lead (20, 20) -> (10, 10) passes through corner (15, 15) of ring
    // 15..25; must be refused for both planned and made rings, and invariant
    // under floating-point shifts such as (0.1, 0.1) and (1/3, 0.7).
    for shift in [(0.0, 0.0), (0.1, 0.1), (1.0 / 3.0, 0.7)] {
        let (dx, dy) = shift;
        let r = pocket(45.0, 45.0, false);
        let to = ring(&[(10.0 + dx, 10.0 + dy), (30.0 + dx, 10.0 + dy), (30.0 + dx, 30.0 + dy), (10.0 + dx, 30.0 + dy)]);
        let inner = ring(&[(15.0 + dx, 15.0 + dy), (25.0 + dx, 15.0 + dy), (25.0 + dx, 25.0 + dy), (15.0 + dx, 25.0 + dy)]);
        let hole = Hole::new(p(20.0 + dx, 20.0 + dy), 4.0).unwrap();
        let holes_choice = EntryChoice::new(EntryKind::Predrilled, 1.0, vec![hole]).unwrap();
        let planned_err = stage()
            .entry_in_level(&to, &r, &Region::empty(), &holes_choice, Level::new(&[], &[to.clone(), inner.clone()]))
            .unwrap_err();
        assert_eq!(planned_err.reason(), NO_SAFE_ENTRY, "planned shift {shift:?}");
        let made_err = stage()
            .entry_in_level(&to, &r, &Region::empty(), &holes_choice, Level::new(&[inner], &[]))
            .unwrap_err();
        assert_eq!(made_err.reason(), NO_SAFE_ENTRY, "made shift {shift:?}");
    }
}

#[test]
fn a_descent_never_feeds_across_a_cut_at_the_depth_of_its_level() {
    let r = pocket(40.0, 40.0, false);
    let to = pocket_ring();
    // The stroke crosses the flat tail at (10, 11.5), at the depth of the
    // level.
    let stroke = open(&[(8.0, 11.5), (12.0, 11.5)]);
    let (crossing, clear) = ([to.clone(), stroke.clone()], [to.clone()]);
    for kind in [EntryKind::Helix, EntryKind::Ramp] {
        let planner = FlatTail(kind);
        let asked = choice(kind);
        let refused = planner.entry_in_level(&to, &r, &Region::empty(), &asked, Level::new(&[], &crossing)).unwrap_err();
        assert_eq!(refused.reason(), DESCENT_CROSSES, "{kind:?}");
        let refused_made = planner.entry_in_level(&to, &r, &Region::empty(), &asked, Level::new(std::slice::from_ref(&stroke), &[])).unwrap_err();
        assert_eq!(refused_made.reason(), DESCENT_CROSSES, "made cut {kind:?}");
        assert!(planner.entry_in_level(&to, &r, &Region::empty(), &asked, Level::new(&[], &clear)).is_ok(), "{kind:?}");
    }
    // Also pin the stretch from approach().last() when approach ends at depth.
    struct ApproachAtDepth;
    impl EntryPlanner for ApproachAtDepth {
        fn entry(&self, first: &Cut, r: &KernelRegion, _cleared: &Region, e: &EntryChoice) -> Result<Verdict<Entry>, Refusal> {
            let tool = r.planar().map(|q| q.tool()).ok_or_else(|| Refusal::new(Stage::Entry, "planar only"))?;
            let at = first.curve().pts()[0];
            let proof = Proof::IntoMaterial { area: Area::new(square_area(p(0.0, 0.0), 40.0)?)?, angle_or_pitch: Positive::new(Stage::Entry, 5.0)? };
            Entry::new(EntryKind::Ramp, vec![PlanePoint::new(p(10.0, 13.0), at.depth())?], vec![at], proof, e, tool).map(Verdict::done)
        }
        fn exit(&self, last: &Cut, r: &KernelRegion, cleared: &Region) -> Result<Exit, Refusal> {
            stage().exit(last, r, cleared)
        }
    }
    let refused_approach = ApproachAtDepth
        .entry_in_level(&to, &r, &Region::empty(), &choice(EntryKind::Ramp), Level::new(&[], &crossing))
        .unwrap_err();
    assert_eq!(refused_approach.reason(), DESCENT_CROSSES);

    let above = open(&[(12.0, 12.0), (12.0, 14.0)]);
    let level = [to.clone(), above];
    assert!(
        FlatTail(EntryKind::Ramp).entry_in_level(&to, &r, &Region::empty(), &choice(EntryKind::Ramp), Level::new(&[], &level)).is_ok(),
        "a cut under the slope above the level is no crossing"
    );
}

#[test]
fn a_lead_out_never_crosses_a_move_of_its_level() {
    let r = band(Region::empty());
    let last = edge_ring();
    let free = stage().exit(&last, &r, &Region::empty()).unwrap();
    let stroke = across_path(&lead_out_path(&free));
    assert!(cross(&lead_out_path(&free), &stroke), "the stroke crosses the free lead-out");
    let (made, links) = ([last.clone()], [stroke.clone()]);
    let x = stage().exit_in_level(&last, &r, &Region::empty(), Level::new(&made, &[]).with_links(&links)).unwrap();
    assert!(!cross(&lead_out_path(&x), &stroke), "the lead-out crosses a link of its level");
    if x.lead_out().is_none() {
        assert_eq!(x.fallback().map(|f| f.reason()), Some(LEAD_OUT_CROSSES), "the lift is named");
    }
    let made_stroke = [last.clone(), open(&[(stroke[0].x, stroke[0].y), (stroke[1].x, stroke[1].y)])];
    let x_made = stage().exit_in_level(&last, &r, &Region::empty(), Level::new(&made_stroke, &[])).unwrap();
    assert!(!cross(&lead_out_path(&x_made), &stroke), "the lead-out crosses a cut already made");
}

#[test]
fn a_planner_that_does_not_read_the_level_is_held_to_it_for_the_lead_out() {
    let (band_r, last) = (band(Region::empty()), edge_ring());
    let stroke = across_path(&lead_out_path(&Blind.exit(&last, &band_r, &Region::empty()).unwrap()));
    let links = [stroke.clone()];
    let made = [last.clone()];
    let x = Blind.exit_in_level(&last, &band_r, &Region::empty(), Level::new(&made, &[]).with_links(&links)).unwrap();
    assert!(x.lead_out().is_none(), "the crossing lead-out is dropped");
    assert_eq!(x.fallback().map(|f| f.reason()), Some(LEAD_OUT_CROSSES));
    let made_stroke = [last.clone(), open(&[(stroke[0].x, stroke[0].y), (stroke[1].x, stroke[1].y)])];
    let x_made = Blind.exit_in_level(&last, &band_r, &Region::empty(), Level::new(&made_stroke, &[])).unwrap();
    assert!(x_made.lead_out().is_none(), "the crossing lead-out against a made cut is dropped");
    assert_eq!(x_made.fallback().map(|f| f.reason()), Some(LEAD_OUT_CROSSES));
    let clear = Blind.exit_in_level(&last, &band_r, &Region::empty(), Level::new(&made, &[])).unwrap();
    assert!(clear.lead_out().is_some(), "a clear lead-out stays");
}
