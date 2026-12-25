//! #4026 (K3 of the path kernel): the kernel plan of K4 round the disc of
//! #3934 and the dog bone of #3741, Inside and Outside, with the kernel's
//! load stage at a constant engagement of 25 % (the planned 60 degrees of
//! the old tables), read with the law measures of #4154. The readings are
//! pinned as measured, against the kernel plan without load control and
//! the old planners' rows (`laws_pockets.rs`). The path is the cuts of
//! the plan without the entry leads (`cuts_path_with`, #4269). Since #4260
//! the pin counts the unnamed moves against the full record of the load
//! stage: the over places of the control (#4026) and the over places of
//! the link read (#4272).

use super::common::law_measure::measure;
use super::fixture::{R, STEP, parts, planned_deg, spec_round, stock};
use super::k4_order_link::{Left, Load, cuts_path_and_plan_with, cuts_path_with, kernel_region};
use camcraft_motion::geo2d::Point2;
use camcraft_pathkernel::load::{LoadControl, LoadStage, OverLimit, Reach, Trochoid};
use camcraft_pathkernel::order::StartSide;
use camcraft_pathkernel::Verdict;

/// For each part and side, without load control (`None`: the K4 plan,
/// each cut above the limit named) and with constant engagement:
/// [feed moves above the limit, the worst engagement in degrees, the
/// moves above the limit with no named place within one tool radius].
/// A move is named by the full record of the load stage: the over places
/// of the control (#4026) and the over places of the link read (#4272,
/// `LoadStage::read_links`). Measured; the old 2D Pocket rows are over 20
/// worst 178 (disc) and over 32 worst 180 (dog bone). The worst Inside is
/// the first ring round the part: a full-width cut with no pass beside
/// it, named (`FRESH_CUT`). Every row reads 0 unnamed since #4260. Before
/// #4260 the control-only record left 19 and 81 unnamed on the disc
/// Outside rows, 13 and 69 on the dog bone Outside rows, and 1 on each
/// Inside row with constant engagement: the unnamed moves sat on the stock
/// edge line, where the air approach of #4254 feeds at depth from the edge
/// band into the start of a piece, and the control reads the cuts only.
/// The link read names these stretches; the cause is in
/// `docs/decisions/4260-k3-stock-edge-read.md`. Since #4555 (boundary edge
/// cell marks) and #4615 (8x8 sub-cell clear), the disc Outside row with
/// constant engagement went from [344, 122, 0] (before #4555) to [350,
/// 122, 0] (#4555 alone) to [348, 122, 0] (with sub-cell clear) to [350,
/// 122, 0] (#4636: a sub-cell that a disc only cuts keeps its material, so
/// the control reads the rim of a cut up to one sub-cell wider). The link
/// read still names every over move, so the unnamed count stays 0. The path
/// is the cuts-only path of the plan (`cuts_path_with`): the approach
/// stretches are its feeds.
const READ: [(&str, &str, [u32; 3], [u32; 3]); 4] = [
    ("disc", "Inside", [3507, 173, 0], [833, 173, 0]),
    ("disc", "Outside", [415, 145, 0], [350, 122, 0]),
    ("dog bone", "Inside", [2587, 173, 0], [581, 173, 0]),
    ("dog bone", "Outside", [739, 180, 0], [683, 143, 0]),
];

#[test]
fn kernel_load_control_round_the_disc_and_the_dog_bone() {
    let load = STEP / (2.0 * R);
    let stage = LoadStage::new(load).unwrap();
    let ce = LoadControl::constant(load, Reach::Rings).unwrap();
    let mut got = Vec::new();
    for (pname, part) in parts() {
        let reader = Left(stock(), part.clone());
        for (sname, side) in [("Inside", StartSide::Inside), ("Outside", StartSide::Outside)] {
            let spec = spec_round(&part, planned_deg(STEP, R));
            let mut rows = Vec::new();
            for lc in [LoadControl::None, ce] {
                let load_arg: Load = Some((&stage, lc, &reader));
                let (path, plan, _, v) = cuts_path_and_plan_with(&part, side, load_arg);
                let r = measure(&path, &spec).unwrap();
                let ctl = v.as_ref().and_then(|v| v.out()).unwrap();
                let Verdict::Done { out: links, .. } = stage.read_links(&plan, &kernel_region(&part), &reader, R).unwrap() else {
                    panic!("the link read is done");
                };
                eprintln!("{pname} {sname} {lc:?}: {}", r.row());
                eprintln!("  {} curves, {} named places; notes {:?}", ctl.set().curves().len(), ctl.over().len(), path.notes);
                assert_eq!(r.crossings.count, 0, "{pname} {sname}: no feed crosses another");
                assert_eq!(r.leaves.count, 0, "{pname} {sname}: each feed stays in the reach");
                assert_eq!(r.named_lifts, r.lifts.count, "{pname} {sname}: each lift has a named reason");
                // A move is named when a place of the full load record is
                // within one tool radius: the over places of the control
                // (#4026) and the over places of the link read (#4272).
                let named = |q: &&Point2| {
                    ctl.over().iter().any(|o| (o.at().x - q.x).hypot(o.at().y - q.y) <= R)
                        || links.over().iter().any(|o| (o.at().x - q.x).hypot(o.at().y - q.y) <= R)
                };
                let unnamed: Vec<&Point2> = r.over.places.iter().filter(|q| !named(q)).collect();
                eprintln!("  unnamed over moves at {:?}", unnamed.iter().take(6).collect::<Vec<_>>());
                rows.push([r.over.count as u32, r.worst_deg.round() as u32, unnamed.len() as u32]);
            }
            got.push((pname, sname, rows[0], rows[1]));
        }
    }
    assert_eq!(got, READ.to_vec(), "the load readings of the kernel");
}

/// #4260 (K3): on the Outside rows, every feed move the meter reads above
/// the limit has a named place of the load stage's full record within one
/// tool radius: an over place of the control (#4026) or an over place of
/// the link read (#4272). The baseline (before the fix) leaves the unnamed
/// moves on the stock edge line: the air approach of #4254 feeds at depth
/// from the edge band into the start of a piece, and edge-band runs connect
/// the piece starts. The control reads the cuts only, so these stretches
/// are not in its record; the link read names them.
#[test]
fn every_over_move_on_the_outside_rows_is_named() {
    let load = STEP / (2.0 * R);
    let stage = LoadStage::new(load).unwrap();
    let ce = LoadControl::constant(load, Reach::Rings).unwrap();
    for (pname, part) in parts() {
        let reader = Left(stock(), part.clone());
        let spec = spec_round(&part, planned_deg(STEP, R));
        for (lc_name, lc) in [("None", LoadControl::None), ("CE", ce)] {
            let load_arg: Load = Some((&stage, lc, &reader));
            let (path, plan, _, v) = cuts_path_and_plan_with(&part, StartSide::Outside, load_arg);
            let ctl = v.as_ref().and_then(|v| v.out()).unwrap();
            let Verdict::Done { out: links, .. } = stage.read_links(&plan, &kernel_region(&part), &reader, R).unwrap() else {
                panic!("the link read is done");
            };
            let r = measure(&path, &spec).unwrap();
            let named = |q: &&Point2| {
                ctl.over().iter().any(|o| (o.at().x - q.x).hypot(o.at().y - q.y) <= R)
                    || links.over().iter().any(|o| (o.at().x - q.x).hypot(o.at().y - q.y) <= R)
            };
            let unnamed: Vec<&Point2> = r.over.places.iter().filter(|q| !named(q)).collect();
            for q in unnamed.iter().take(8) {
                let cut_near: Vec<(f64, f64)> = ctl
                    .readings()
                    .iter()
                    .map(|rd| ((rd.at().x - q.x).hypot(rd.at().y - q.y), rd.load()))
                    .filter(|(d, _)| *d <= 0.6)
                    .collect();
                let link_named: Vec<&str> = links
                    .over()
                    .iter()
                    .filter(|o| (o.at().x - q.x).hypot(o.at().y - q.y) <= 2.0 * R)
                    .map(OverLimit::reason)
                    .collect();
                eprintln!("#4260 {pname} {lc_name}: unnamed at ({:.3}, {:.3}); cut reads within 0.6: {:?}; link names within 8: {:?}", q.x, q.y, cut_near, link_named);
            }
            assert!(
                unnamed.is_empty(),
                "{pname} Outside {lc_name}: {} over move(s) with no named place within {R}, first at ({:.3}, {:.3})",
                unnamed.len(),
                unnamed.first().map_or(f64::NAN, |q| q.x),
                unnamed.first().map_or(f64::NAN, |q| q.y)
            );
        }
    }
}

/// #4407: the trochoidal pitch is limited by the engagement limit of the
/// stage (the limit times the tool diameter: 0.25 x 8 = 2 mm). A larger
/// asked pitch is not cut down in silence: the load verdict says it.
#[test]
fn a_trochoidal_pitch_above_the_limit_is_said_on_the_status_line() {
    let load = STEP / (2.0 * R);
    let stage = LoadStage::new(load).unwrap();
    let (_, part) = &parts()[0];
    let reader = Left(stock(), part.clone());
    let said = |pitch: f64| {
        let lc = LoadControl::Trochoidal(Trochoid::new(6.0, pitch).unwrap());
        let (path, _, v) = cuts_path_with(part, StartSide::Inside, Some((&stage, lc, &reader)));
        assert!(v.is_some_and(|v| v.out().is_some()), "the load stage gives its curves");
        path.notes.into_iter().filter(|n| n.contains("trochoidal pitch is limited")).collect::<Vec<_>>()
    };
    let limited = said(3.0);
    assert_eq!(limited.len(), 1, "{limited:?}");
    assert!(limited[0].contains("limited to 2.000 mm") && limited[0].contains("asked 3.000 mm"), "{limited:?}");
    assert!(said(1.5).is_empty(), "a pitch within the limit is flown as asked");
}
