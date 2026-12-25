//! #4629: `kit::run` level-move pins and vertex-crossing probes for
//! `entry::level`.

use super::common::curve;
use super::entry_level::{choice, cross, entry_lead_path};
use super::entry_stage::{band, p, ring, stage};
use super::standins::{ReadLoad, RingGuide, ShapeReader, SideOrder, square_area, square_case};
use camcraft_pathkernel::entry::{ArcChoice, DESCENT_CROSSES, EntryChoice, EntryKind, EntryPlanner, EntryStage, Heights, Hole, NO_SAFE_ENTRY};
use camcraft_pathkernel::guide::{Family, GuideChoice, GuidePlanner, GuideSet, RingRef, RingsChoice};
use camcraft_pathkernel::link::{Hop, Level, LinkPolicy, LinkStage};
use camcraft_pathkernel::load::LoadControl;
use camcraft_pathkernel::order::{Direction, OrderChoice, OrderPlanner, OrderedSet, StartSide};
use camcraft_pathkernel::plan::Step;
use camcraft_pathkernel::{AxisControl, KernelRegion, MaterialSide, Recipe, Refusal, Region, Verdict, WorkPlane};

#[test]
fn leads_already_made_are_moves_of_the_level() {
    struct TwoAirCuts;
    impl GuidePlanner for TwoAirCuts {
        fn guide(&self, _r: &KernelRegion, _g: &GuideChoice, _tol: f64) -> Result<Verdict<GuideSet>, Refusal> {
            let c0 = curve(&[(10.0, -23.5), (15.0, -23.5)], false, 0, Family::Row);
            let c1 = curve(&[(5.0, -24.5), (15.0, -24.5)], false, 1, Family::Row);
            Ok(Verdict::done(GuideSet::new(vec![c0, c1])))
        }
    }
    struct KeepOrder;
    impl OrderPlanner for KeepOrder {
        fn order(&self, g: GuideSet, _r: &KernelRegion, _o: &OrderChoice, _s: Option<&Region>) -> Result<Verdict<OrderedSet>, Refusal> {
            let start = g.curves()[0].pts()[0].at();
            let curves = g.curves().to_vec();
            Ok(Verdict::done(OrderedSet::new(&g, curves, start, StartSide::Outside)?))
        }
    }
    fn band_region(_: MaterialSide) -> Result<KernelRegion, Refusal> {
        Ok(band(Region::empty()))
    }
    let hole = Hole::new(p(10.0, -25.5), 4.0).unwrap();
    let entry_choice = EntryChoice::new(EntryKind::Predrilled, 1.0, vec![hole]).unwrap();
    let guide_choice = GuideChoice::Rings(RingsChoice::new(RingRef::Boundary, 0.0, 1.0, None, None).unwrap());
    let recipe = Recipe::new(
        WorkPlane::setup_xy(0.0).unwrap(),
        AxisControl::Normal,
        guide_choice,
        LoadControl::None,
        OrderChoice { start: StartSide::Outside, direction: Direction::Climb },
        LinkPolicy::StayWhereProved,
        entry_choice,
    )
    .unwrap();
    let case = super::kit::Case {
        name: "entry-lead-made-in-level",
        material: MaterialSide::Outside,
        region: band_region,
        stock: square_area(p(10.0, 10.0), 60.0).unwrap(),
        recipe,
        reader: Box::new(ShapeReader(Region::empty())),
        no_split: false,
        recorded: None,
    };
    let planners = super::kit::Planners {
        guide: Box::new(TwoAirCuts),
        order: Box::new(KeepOrder),
        load: Box::new(ReadLoad { blind: true }),
        link: Box::new(LinkStage),
        entry: Box::new(stage()),
    };
    let run = super::kit::run(&planners, &case, StartSide::Outside).unwrap();
    let first_entry_lead = run
        .plan
        .steps()
        .iter()
        .find_map(|s| if let Step::Entry(e) = s { Some(entry_lead_path(e)) } else { None })
        .unwrap();
    assert!(first_entry_lead.len() >= 2, "the first entry has a lead in the plane");
    // No stay-down link in the plan may cross the entry lead already made.
    for s in run.plan.steps() {
        if let Step::Link(Hop::Stay(path)) = s {
            assert!(!cross(&path.points(), &first_entry_lead), "stay-down link crosses earlier entry lead: {:?}", path.points());
        }
    }
}

#[test]
fn kit_run_refuses_hole_lead_crossing_planned_ring_corners() {
    let mut case = square_case().unwrap();
    let hole = Hole::new(p(10.0, 10.0), 4.0).unwrap();
    let e = EntryChoice::new(EntryKind::Predrilled, 1.0, vec![hole]).unwrap();
    case.recipe = Recipe::new(
        *case.recipe.plane(),
        case.recipe.axis(),
        case.recipe.guide(),
        case.recipe.load(),
        case.recipe.order(),
        case.recipe.link(),
        e,
    )
    .unwrap();
    let planners = super::kit::Planners {
        guide: Box::new(RingGuide { extra: 0.0 }),
        order: Box::new(SideOrder),
        load: Box::new(ReadLoad { blind: false }),
        link: Box::new(LinkStage),
        entry: Box::new(stage()),
    };
    let err = super::kit::run(&planners, &case, StartSide::Outside).err().unwrap();
    assert_eq!(err.reason(), NO_SAFE_ENTRY);
}

#[test]
fn helix_flat_circle_crossing_its_own_ring_at_a_vertex_picks_clear_hand() {
    // 1.5 mm helix on `pocket_ring` (10..30): the CCW flat circle leaves its
    // own ring at (10, 13), a chord vertex on the ring edge (10, 30)->(10, 10).
    // The stage must reject the crossing hand and take the clear CW hand.
    let r = super::entry_stage::pocket(40.0, 40.0, false);
    let to = super::entry_stage::pocket_ring();
    let (e, _) = super::entry_level::done(
        stage()
            .entry_in_level(&to, &r, &Region::empty(), &choice(EntryKind::Helix), camcraft_pathkernel::link::Level::new(&[], std::slice::from_ref(&to)))
            .unwrap(),
    );
    assert_eq!(e.kind(), EntryKind::Helix);
    let pts = entry_lead_path(&e);
    assert!(pts.iter().all(|q| q.y <= 10.0 + 1e-6), "clear CW flat circle stays outside the ring: {pts:?}");
}

#[test]
fn exit_lead_out_rejects_a_link_passing_through_a_chord_end_vertex() {
    use camcraft_pathkernel::entry::{EntryPlanner, LEAD_OUT_CROSSES};
    use camcraft_pathkernel::link::Level;
    let r = band(Region::empty());
    let last = super::entry_stage::edge_ring();
    let free = stage().exit(&last, &r, &Region::empty()).unwrap();
    let free_pts = super::entry_level::lead_out_path(&free);
    let mid_idx = free_pts.len() / 2;
    let v = free_pts[mid_idx];
    let (a, b) = (free_pts[mid_idx - 1], free_pts[mid_idx + 1]);
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len = dx.hypot(dy);
    let n = p(-dy / len, dx / len);
    // A stay link whose interior vertex sits on `v` (a chord end of the
    // lead-out) and crosses to the opposite side must be rejected.
    let link_vertex = vec![p(v.x - 2.0 * n.x, v.y - 2.0 * n.y), v, p(v.x + 2.0 * n.x, v.y + 2.0 * n.y)];
    let x = stage().exit_in_level(&last, &r, &Region::empty(), Level::new(std::slice::from_ref(&last), &[]).with_links(&[link_vertex])).unwrap();
    let x_pts = super::entry_level::lead_out_path(&x);
    assert!(x.lead_out().is_none() || x_pts != free_pts, "the lead-out passing through a link vertex is not kept");
    if x.lead_out().is_none() {
        assert_eq!(x.fallback().map(|f| f.reason()), Some(LEAD_OUT_CROSSES));
    }
    // A straight link passing directly through chord end `v` is also rejected.
    let link_straight = vec![p(v.x - 2.0 * n.x, v.y - 2.0 * n.y), p(v.x + 2.0 * n.x, v.y + 2.0 * n.y)];
    let x2 = stage().exit_in_level(&last, &r, &Region::empty(), Level::new(std::slice::from_ref(&last), &[]).with_links(&[link_straight])).unwrap();
    let x2_pts = super::entry_level::lead_out_path(&x2);
    assert!(x2.lead_out().is_none() || x2_pts != free_pts, "the lead-out with a chord end on a link is not kept");
}

#[test]
fn touches_at_ends_and_same_side_bounces_pass_while_vertex_pass_through_refuses() {
    use camcraft_pathkernel::entry::EntryPlanner;
    use camcraft_pathkernel::link::Level;
    let r = super::entry_stage::pocket(40.0, 40.0, false);
    let to = super::entry_stage::pocket_ring();
    let hole = Hole::new(p(20.0, 10.0), 4.0).unwrap();
    let holes = EntryChoice::new(EntryKind::Predrilled, 1.0, vec![hole]).unwrap();
    // Lead (20, 10) -> (10, 10) on its own ring, link ending on the lead,
    // and link bouncing off the lead on the same side all pass.
    let end_on_lead = vec![p(15.0, 14.0), p(15.0, 10.0)];
    let same_side = vec![p(15.0, 14.0), p(15.0, 10.0), p(16.0, 14.0)];
    for link in [end_on_lead, same_side] {
        let lvl = Level::new(&[], std::slice::from_ref(&to)).with_links(std::slice::from_ref(&link));
        assert!(stage().entry_in_level(&to, &r, &Region::empty(), &holes, lvl).is_ok(), "touch link {link:?} must pass");
    }
    // A link with its interior vertex on the lead crossing to the opposite side refuses.
    let through = vec![p(15.0, 14.0), p(15.0, 10.0), p(15.0, 6.0)];
    let err = stage()
        .entry_in_level(&to, &r, &Region::empty(), &holes, Level::new(&[], std::slice::from_ref(&to)).with_links(&[through]))
        .unwrap_err();
    assert_eq!(err.reason(), NO_SAFE_ENTRY);
}

#[test]
fn arc_lead_running_along_a_ring_edge_into_the_ring_is_refused() {
    let r = band(Region::empty());
    let last = super::entry_stage::edge_ring();
    let stage_r2 = EntryStage::new(Heights::new(5.0, 2.0, 10.0).unwrap(), ArcChoice::new(2.0, 90.0).unwrap(), 0.01).unwrap();
    let free = super::entry_level::done(stage_r2.entry(&last, &r, &Region::empty(), &choice(EntryKind::ArcLead)).unwrap()).0;
    let lead = entry_lead_path(&free);
    assert!(lead.len() >= 3, "the arc lead has a straight segment and an arc");
    let (q, a, next) = (lead[0], lead[1], lead[2]);
    // Put a closed ring whose edge runs along the straight line q -> a and
    // wraps to the side of `next` so the arc enters the ring cleanly at `a`.
    let (dx, dy) = (a.x - q.x, a.y - q.y);
    let len = dx.hypot(dy);
    let (tx, ty) = (dx / len, dy / len);
    let side_sign = if (a.x - q.x) * (next.y - a.y) - (a.y - q.y) * (next.x - a.x) >= 0.0 { 1.0 } else { -1.0 };
    let (nx, ny) = (-ty * side_sign, tx * side_sign);
    let e0 = p(q.x + 0.3 * dx, q.y + 0.3 * dy);
    let e1 = p(a.x + 0.5 * tx, a.y + 0.5 * ty);
    let ring_on_line = ring(&[
        (e0.x, e0.y),
        (e1.x, e1.y),
        (e1.x + 3.0 * nx, e1.y + 3.0 * ny),
        (e0.x + 3.0 * nx, e0.y + 3.0 * ny),
    ]);
    let planned = [last.clone(), ring_on_line];
    let lvl = Level::new(&[], &planned);
    let err = stage_r2.entry_in_level(&last, &r, &Region::empty(), &choice(EntryKind::ArcLead), lvl).unwrap_err();
    assert_eq!(err.reason(), NO_SAFE_ENTRY, "the crossing arc lead along the ring edge is rejected");
}

#[test]
fn chord_between_two_touches_and_overlapping_opposite_exits_refuse_with_fix() {
    let r = super::entry_stage::pocket(45.0, 45.0, false);
    let to = ring(&[(10.0, 10.0), (30.0, 10.0), (30.0, 30.0), (10.0, 30.0)]);
    let hole = Hole::new(p(5.0, 5.0), 4.0).unwrap();
    let holes = EntryChoice::new(EntryKind::Predrilled, 1.0, vec![hole]).unwrap();
    // Diagonal chord (10, 10) -> (30, 30) through the square ring `box_ring`
    // touches at two opposite corners with an interior chord not on the ring:
    // the two touches must not merge into one exterior run.
    let box_ring = ring(&[(12.0, 12.0), (20.0, 12.0), (20.0, 20.0), (12.0, 20.0)]);
    let hole_diag = Hole::new(p(24.0, 24.0), 4.0).unwrap();
    let diag_choice = EntryChoice::new(EntryKind::Predrilled, 1.0, vec![hole_diag]).unwrap();
    let planned_diag = [to.clone(), box_ring.clone()];
    let err = stage()
        .entry_in_level(&to, &r, &Region::empty(), &diag_choice, Level::new(&[], &planned_diag))
        .unwrap_err();
    assert_eq!(err.reason(), NO_SAFE_ENTRY);

    // An overlapping S-bend link where the lead enters along a ring edge from
    // outside and exits from the other end on the opposite side must refuse,
    // and DESCENT_CROSSES carries `.fix(..)`.
    struct Blind(EntryStage);
    impl EntryPlanner for Blind {
        fn entry(&self, first: &camcraft_pathkernel::plan::Cut, r: &KernelRegion, c: &Region, e: &EntryChoice) -> Result<Verdict<camcraft_pathkernel::entry::Entry>, Refusal> {
            self.0.entry(first, r, c, e)
        }
        fn exit(&self, last: &camcraft_pathkernel::plan::Cut, r: &KernelRegion, c: &Region) -> Result<camcraft_pathkernel::entry::Exit, Refusal> {
            self.0.exit(last, r, c)
        }
    }
    let s_link = [p(6.0, 8.0), p(6.0, 6.0), p(8.0, 8.0), p(9.0, 6.0)];
    let planned_s = std::slice::from_ref(&to);
    let links_s = [s_link.to_vec()];
    let err = Blind(stage())
        .entry_in_level(&to, &r, &Region::empty(), &holes, Level::new(&[], planned_s).with_links(&links_s))
        .unwrap_err();
    assert_eq!(err.reason(), DESCENT_CROSSES);
    assert!(err.fix_text().is_some(), "DESCENT_CROSSES carries fix guidance");

    // Two touches at (15, 10) and (25, 30) joined by an interior chord
    // (15, 10) -> (25, 30) not on `to` must not merge into one exterior run.
    struct ChordDescent;
    impl EntryPlanner for ChordDescent {
        fn entry(
            &self,
            first: &camcraft_pathkernel::plan::Cut,
            r: &KernelRegion,
            _c: &Region,
            e: &EntryChoice,
        ) -> Result<Verdict<camcraft_pathkernel::entry::Entry>, Refusal> {
            use camcraft_pathkernel::entry::{Area, Proof};
            use camcraft_pathkernel::{PlanePoint, Positive, Stage};
            let tool = r.planar().map(|q| q.tool()).unwrap();
            let at = first.curve().pts()[0];
            let d = at.depth();
            let proof = Proof::IntoMaterial { area: Area::new(square_area(p(20.0, 20.0), 45.0)?)?, angle_or_pitch: Positive::new(Stage::Entry, 5.0)? };
            let descent = vec![
                PlanePoint::new(p(15.0, 5.0), d)?,
                PlanePoint::new(p(15.0, 10.0), d)?,
                PlanePoint::new(p(25.0, 30.0), d)?,
                at,
            ];
            camcraft_pathkernel::entry::Entry::new(EntryKind::Ramp, vec![PlanePoint::new(p(15.0, 5.0), d + 2.0)?], descent, proof, e, tool)
                .map(Verdict::done)
        }
        fn exit(&self, last: &camcraft_pathkernel::plan::Cut, r: &KernelRegion, c: &Region) -> Result<camcraft_pathkernel::entry::Exit, Refusal> {
            stage().exit(last, r, c)
        }
    }
    let out_cut = camcraft_pathkernel::plan::Cut::new(curve(&[(25.0, 35.0), (35.0, 35.0)], false, 0, Family::Row), None).unwrap();
    let planned_chord = [out_cut.clone(), to];
    let chord_err = ChordDescent
        .entry_in_level(&out_cut, &r, &Region::empty(), &choice(EntryKind::Ramp), Level::new(&[], &planned_chord))
        .unwrap_err();
    assert_eq!(chord_err.reason(), DESCENT_CROSSES);
}
