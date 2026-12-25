//! #8220 / #8293: a pair of helices that meets at one depth near a move's
//! end, where no pair of their chords crosses, still crosses when another
//! chord pair crosses with overlapping bands (the whole-band reading). Law (a)
//! clears such a pair only by proving the two whole curves apart; a
//! meeting in an end neighbourhood fails the proof. Pinned: the counted
//! review's probe, the same pair cut back 200 ways at every production
//! tolerance, and every near-end case our fuzz of the per-chord read
//! found (#8220 decision record). The proof's own parts are pinned too:
//! a spiral's bow at its larger radius and its radius ramp, the slack on
//! the XY reach, a pair it clears only by halving its spans finely, a
//! proof kept per move pair, and a pair whose chords cross at one depth.
//!
//! Gate map (#8220): covers camcraft_sim::verify (crossing).
//!
//! Provenance: a helix linear in Z over its sweep (RS-274 G2/G3 with a Z
//! word); fixtures from the counted review and from our own fuzz of the
//! law against the true curves.

use camcraft_sim::cl::{Move, MoveKind, Toolpath};
use camcraft_sim::geo2d::Point2;
use camcraft_sim::geometry::Point3;
use camcraft_sim::verify::{
    crossed_pairs, crossed_pairs_all, verify_crossed_pairs, verify_crossed_pairs_all,
};

fn feed(a: Point3, b: Point3) -> Move {
    Move::new(MoveKind::Feed, a, b, Some(400.0))
}

/// The pairs at chord tolerance `tol`, the same for the generators' law
/// and the verifier's, bucketed and all-pairs.
fn pairs_at(moves: Vec<Move>, tol: f64) -> Vec<[usize; 2]> {
    let t = Toolpath {
        moves,
        ..Toolpath::default()
    };
    let all = crossed_pairs_all(&t, tol);
    assert_eq!(
        crossed_pairs(&t, tol),
        all,
        "the bucketed law and the reference agree"
    );
    assert_eq!(
        verify_crossed_pairs(&t, tol),
        all,
        "the verifier reads the pair the same"
    );
    assert_eq!(
        verify_crossed_pairs_all(&t, tol),
        all,
        "the verifier's reference too"
    );
    all
}

/// A helix about `c` whose radius runs from `r0` to `r1` (a circle
/// where they agree) as it turns `sweep` from angle `th0`, from `z0`
/// to `z1` (the fuzz's own ends).
fn spiral(
    c: (f64, f64),
    (r0, r1): (f64, f64),
    th0: f64,
    sweep: f64,
    ccw: bool,
    (z0, z1): (f64, f64),
) -> Move {
    let at = |s: f64| {
        let (th, r) = (
            th0 + if ccw { sweep * s } else { -sweep * s },
            r0 + (r1 - r0) * s,
        );
        Point3::new(c.0 + r * th.cos(), c.1 + r * th.sin(), z0 + (z1 - z0) * s)
    };
    feed(at(0.0), at(1.0)).with_arc(Point2::new(c.0, c.1), ccw)
}

/// A straight feed from `p` to `q` (the fuzz's own reading of the end).
fn line(p: (f64, f64, f64), q: (f64, f64, f64)) -> Move {
    feed(
        Point3::new(p.0, p.1, p.2),
        Point3::new(p.0 + (q.0 - p.0), p.1 + (q.1 - p.1), p.2 + (q.2 - p.2)),
    )
}

/// The counted review's near-end pair (#8293): A, a circle helix about
/// (4.766, 1.274) of radius 1.988, cut back to a share `f` of its sweep
/// and its drop, against B, a circle helix about (8.230, -2.494) of
/// radius 7.077. They meet in XY at (3.1508, 2.4335) at one depth (Z
/// -0.26078, apart by 2.2e-16 in an independent circle intersection),
/// within a chord of A's end, and again elsewhere 0.042 apart.
fn near_end_pair(f: f64) -> Vec<Move> {
    let arc = |c: (f64, f64), r: f64, th: f64, sweep: f64, ccw: bool, z0: f64, z1: f64| {
        let at = |t: f64| {
            let a = th + if ccw { sweep * t } else { -sweep * t };
            Point3::new(c.0 + r * a.cos(), c.1 + r * a.sin(), z0 + t * (z1 - z0))
        };
        feed(at(0.0), at(1.0)).with_arc(Point2::new(c.0, c.1), ccw)
    };
    let a = arc(
        (4.766, 1.274),
        1.988320731645973,
        0.8634039768682609,
        1.672836314104719 * f,
        true,
        -0.39253112388228084,
        -0.39253112388228084 + 0.13312008418669624 * f,
    );
    let b = arc(
        (8.229837650690648, -2.493998463732236),
        7.0765219481897885,
        -0.7469420279679762,
        3.857491808325203,
        false,
        -0.5126380960332568,
        -0.20566865141753166,
    );
    vec![a, b]
}

#[test]
fn reviewer_near_end_same_depth_probe() {
    // The meeting lies under no crossing chord pair: only the proof over
    // both whole curves sees it, and it fails, so the pair keeps the band.
    assert_eq!(
        pairs_at(near_end_pair(0.989_741_050_535_56), 0.01),
        vec![[0, 1]]
    );
}

#[test]
fn a_near_end_meeting_holds_at_every_cut_back_and_tolerance() {
    // A cut back so that the one-depth meeting slides from inside A to
    // its very end: wherever the meeting is still on A, the pair crosses
    // at every production chord tolerance, as on main.
    let meet = 0.989_741_050_535_56;
    for k in 0..200 {
        let f = meet + (1.0 - meet) * f64::from(k) / 200.0;
        for tol in [0.001, 0.005, 0.01, 0.1] {
            assert_eq!(
                pairs_at(near_end_pair(f), tol),
                vec![[0, 1]],
                "share {f} at tol {tol}"
            );
        }
    }
}

#[test]
fn every_near_end_meeting_the_fuzz_found_still_crosses() {
    // Each pair meets in truth at one depth (dz within 5e-3) within a few
    // percent of a move's end, and again apart elsewhere; main flags each
    // through the other meeting's chord pair. The per-chord read of the
    // first #8220 heads passed them. Fuzz set, case, tolerance, and each
    // true meeting's dz, sine and end share (of the nearer move end).
    let cases: [(f64, [Move; 2]); 13] = [
    // r2tr 1695, tol 0.01: dz 0.004900 sine 0.28768 end 0.01007; dz -0.162460 sine 0.28768 end 0.02941
    (0.01, [spiral((-2.637, 3.681), (3.474254868407922, 3.474254868407922), 1.8665994590613755, 6.047666230985292, false, (-1.9421348423955533, -4.8296827668892774)),
        spiral((-3.1481865881692483, 6.54820313386329), (0.5918391118993169, 0.5918391118993169), -0.35759660993573883, 2.497654729321031, true, (-1.5853559235449115, -1.9828700198532034))]),
    // r2tr 2571, tol 0.001: dz -0.004000 sine 0.09219 end 0.00273; dz -0.029236 sine 0.09219 end 0.06035
    (0.001, [spiral((0.397, 4.396), (1.9591295879559518, 1.9591295879559518), -1.4863409361821063, 6.06695108947414, true, (-1.1083051262408044, -0.6255124985475198)),
        spiral((-0.7952859529596004, 3.582126451636474), (0.5185451788026045, 0.5185451788026045), -2.405314511111583, 4.353706256586768, false, (-0.6866709612072477, -0.34021402545429985))]),
    // r2tr 6647, tol 0.005: dz 0.237214 sine 0.21732 end 0.10759; dz 0.000000 sine 0.21732 end 0.00356
    (0.005, [spiral((2.15, 4.271), (7.731788190476043, 7.731788190476043), 2.030216210180739, 1.6762622194842538, false, (2.3022382547744904, 2.4356309638490456)),
        spiral((7.512252939078092, 8.254169096984874), (1.082013296227963, 1.082013296227963), 0.3671919912779411, 4.888510579006535, true, (2.4240745844294547, 0.08998271541171432))]),
    // r2tr 7604, tol 0.005: dz -0.080679 sine 0.06374 end 0.17954; dz 0.002000 sine 0.06374 end 0.01246
    (0.005, [spiral((-3.117, 1.243), (1.9643719676370788, 1.9643719676370788), -2.8834446891613696, 3.454819458885227, false, (-0.37810678366316175, -0.10318098647733631)),
        spiral((-3.2447939120030638, 1.4550266489931407), (1.7468106947604285, 1.7468106947604285), 2.8791027801826248, 1.3124835809661328, false, (-0.23029433492342966, -0.2407387474053153))]),
    // r2tr 8180, tol 0.01: dz -0.109670 sine 0.53584 end 0.27947; dz 0.000000 sine 0.53584 end 0.00123
    (0.01, [spiral((-4.218, 0.079), (5.5187461648781735, 5.5187461648781735), -1.069108289203398, 2.404384057732412, false, (-1.4839031400086755, -1.2925683360689444)),
        spiral((-5.376624251785696, -4.82411629668627), (0.5805957527074084, 0.5805957527074084), -2.435481949154677, 4.358640067798094, true, (-1.4210233621022932, -1.074173806128063))]),
    // r2tr 9298, tol 0.005: dz 0.004900 sine 0.13968 end 0.00186; dz -0.017404 sine 0.13968 end 0.08466
    (0.005, [spiral((1.122, 3.565), (4.472757425441645, 4.472757425441645), 2.014421033871205, 4.049907529435528, false, (-2.0497650210381426, -1.7274836198507677)),
        spiral((2.452040369359268, 4.086555918286067), (3.144111927067552, 3.144111927067552), 0.8281537339620897, 0.9909416421840549, false, (-1.9491129343872682, -1.8702563040526718))]),
    // r2tr 14573, tol 0.01: dz -0.253306 sine 0.16138 end 0.21621; dz -0.004000 sine 0.16138 end 0.00460
    (0.01, [spiral((1.622, -4.91), (1.754146596625985, 1.754146596625985), -1.6045277091073853, 1.999793546890605, false, (0.6586450376197721, -0.2961860468329691)),
        spiral((3.062768539086557, 0.6280455375058942), (7.446537911339665, 7.446537911339665), 2.317064398178008, 5.517496303541053, true, (1.7040415237227342, -0.9303689068767235))]),
    // r2tr 17229, tol 0.01: dz 0.401540 sine 0.08123 end 0.15976; dz -0.001000 sine 0.08123 end 0.00158
    (0.01, [spiral((0.6, -4.89), (3.373032324077353, 3.373032324077353), -2.1441034672147223, 5.847817040220715, false, (-0.6657238121980171, -0.20036931807394526)),
        spiral((0.6419536398607403, -5.2810357107590225), (3.079752480980382, 3.079752480980382), 3.1290527178695013, 5.100351442279671, true, (-0.6566710536870439, -0.6972583608642782))]),
    // r3ty 661, tol 0.01: dz 0.004000 sine 0.98718 end 0.00325; dz -0.023632 sine 0.98718 end 0.02543
    (0.01, [spiral((0.05364011894113238, 0.012201312984261165), (0.12238148218082896, 0.12238148218082896), -2.7274605705797628, 5.643037956603342, false, (-0.2570528252767519, -0.266033999125238)),
        spiral((-0.06984244164812188, -0.07300769670636394), (0.10849173380007418, 0.10849173380007418), 1.4246451736689085, 4.541187023303009, true, (-0.23346505324769115, -0.26960267136086336))]),
    // r3ty 1133, tol 0.005: dz -0.028208 sine 0.98527 end 0.05059; dz -0.002000 sine 0.73393 end 0.00501
    (0.005, [spiral((0.048652171144234424, 0.06956890361929963), (0.08762449662760247, 0.249552228409585), 2.1106859600352132, 4.9196443003348715, true, (-0.015201715925520887, -0.023031573012042526)),
        spiral((-0.061177888324582756, 0.05610048608476911), (0.052320430163353145, 0.1290120588293786), 1.2047201003677248, 3.7975926301833374, true, (0.013525331463442064, -0.016694950483709448))]),
    // r3ty 2141, tol 0.005: dz -0.000000 sine 0.51466 end 0.00180; dz -0.093220 sine 0.43401 end 0.14585
    (0.005, [spiral((-0.04552621605396297, 0.0692365795036528), (0.10270121186854525, 0.10270121186854525), 2.538537655336098, 4.943739992426314, false, (0.686520902603027, 0.45047470545630586)),
        spiral((-0.00510337400729069, 0.040716730528687545), (0.09808667741856292, 0.07630868179094552), 2.440409500616939, 4.501874628589682, true, (0.5807579209145783, 0.573592964911378))]),
    // r3wr 473, tol 0.01: dz 0.004000 sine 0.50037 end 0.00303; dz 0.109361 sine 0.50037 end 0.24177
    (0.01, [spiral((-0.295, 1.642), (1.1269296689737969, 1.1269296689737969), 2.9856498927355384, 4.127419303622776, true, (-1.9038312682342156, -1.9366762274534393)),
        spiral((3.798, 3.887), (5.609791705600161, 5.609791705600161), -1.2656876250454125, 5.183044862193681, false, (-2.6218849900865213, -0.14716335983099382))]),
    // f30 19299, tol 0.1: dz -0.039055 sine 0.71963 end 0.03286; dz 0.000000 sine 0.71963 end 0.00700
    (0.1, [spiral((1.715, -4.693), (3.7079805478810064, 3.7079805478810064), -0.9097797127844172, 5.518161207511333, true, (-0.785915705628943, -0.8298278372766115)),
        spiral((4.321, -4.099), (2.7289945063291676, 2.7289945063291676), 1.9641440226008848, 3.3923453240291908, false, (-0.7615648355315014, -0.7885602618811975))]),
    ];
    for (k, (tol, pair)) in cases.into_iter().enumerate() {
        assert_eq!(
            pairs_at(pair.to_vec(), tol),
            vec![[0, 1]],
            "case {k} at tol {tol}"
        );
    }
}

#[test]
fn a_growing_spiral_bows_by_its_larger_radius() {
    // A spiral growing from radius 4.0 to 11.8 over 2.99 rad and a feed
    // that meets it once at sine 0.45, 0.001 below in truth (broad fuzz
    // case 5087). Bounded at its smaller radius, the bow reads the two
    // curves apart.
    let s = spiral(
        (2.181, -2.735),
        (3.9969802160068064, 11.805326457097022),
        2.93177820144079,
        2.986065546383439,
        false,
        (-2.098381055702143, -3.5241223320121198),
    );
    let l = line(
        (3.7335149410707196, 4.992134979713782, -2.794003270944028),
        (1.8803379564302531, 5.550754114719616, -2.894003270944028),
    );
    assert_eq!(pairs_at(vec![s, l], 0.01), vec![[0, 1]]);
}

#[test]
fn the_reach_keeps_a_slack_over_the_rounding() {
    // A circle helix and a straight feed that meet once at sine 0.29,
    // 0.004 apart in truth (shallow fuzz case 104). With no slack on the
    // XY reach a span pair at the meeting reads farther apart than its
    // bows, the rounding of its ends.
    let h = spiral(
        (0.0, 0.0),
        (4.923923722637747, 4.923923722637747),
        -1.6048795069168842,
        4.094599212567811,
        false,
        (0.0, -0.19550271139810482),
    );
    let l = line(
        (-4.3420846413486185, 1.8550610624550627, -1.8535193649846247),
        (-2.7569857200808214, 4.970134854798387, 1.641652064566228),
    );
    assert_eq!(pairs_at(vec![h, l], 0.01), vec![[0, 1]]);
}

#[test]
fn a_pair_a_micron_past_the_tolerance_is_cleared_by_fine_spans() {
    // Two circle helices that meet at sine 0.44, 0.006 apart (a micron
    // past the 5e-3 tolerance), and again 0.29 apart (broad fuzz case
    // 594). Clearing the first meeting takes spans far under a hundredth
    // of a millimetre and more than a few halvings; main holds the pair.
    // At 0.001 the chords stay apart too and the pair is cleared; at 0.01
    // they come within the chord reach of the meeting and it keeps the band.
    let a = spiral(
        (-2.981, 3.112),
        (2.439836631370736, 2.439836631370736),
        -2.946746741196578,
        6.12829427561689,
        true,
        (-0.9503267402685034, -3.8763717203270858),
    );
    let b = spiral(
        (3.031, 1.521),
        (3.9352708558085245, 3.9352708558085245),
        3.0856318650160475,
        2.813237708245226,
        false,
        (-2.3927184126185606, -2.168848068938689),
    );
    assert_eq!(
        pairs_at(vec![a, b], 0.001),
        Vec::<[usize; 2]>::new()
    );
    assert_eq!(pairs_at(vec![a, b], 0.01), vec![[0, 1]]);
}

/// A feed of the fuzz from `p` to `q` about `c` (an arc where `c` is
/// given), at the ends and the lattice centre the fuzz wrote.
fn fuzz_move(p: (f64, f64, f64), q: (f64, f64, f64), c: Option<((f64, f64), bool)>) -> Move {
    let m = feed(Point3::new(p.0, p.1, p.2), Point3::new(q.0, q.1, q.2));
    match c {
        Some(((x, y), ccw)) => m.with_arc(Point2::new(x, y), ccw),
        None => m,
    }
}

#[test]
fn a_spiral_bows_by_its_radius_ramp_not_its_radius_alone() {
    // A spiral and a circle helix 2.5e4 mm off the origin that meet at
    // one depth (dz 4.9e-10) near an end (review fuzz seed 404, case
    // 143). Bounded by its radius alone, without the ramp term
    // 2 |dr / dtheta|, the spiral's bow reads the two curves apart.
    let pair = || {
        vec![
            fuzz_move(
                (-25007.835664041875, 30990.64994697775, -1.8323912502713597),
                (-25005.94437677819, 30993.377192528926, -2.067658267278645),
                Some(((-25004.497364, 30993.676149), false)),
            ),
            fuzz_move(
                (-25004.276523714354, 30991.11209887349, 0.0),
                (-25006.738870191937, 30992.79784268082, -1.995418721336589),
                Some(((-25000.0, 31000.0), true)),
            ),
        ]
    };
    for tol in [0.001, 0.005, 0.01] {
        assert_eq!(pairs_at(pair(), tol), vec![[0, 1]], "tol {tol}");
    }
}

#[test]
fn each_move_pair_keeps_its_own_proof() {
    // A helix and two straight legs (review fuzz seed 404, case 1213).
    // The helix and the first leg meet at one depth (dz 2.9e-3); the
    // helix and the second leg are proven apart. A proof kept for the
    // helix alone, not for the pair, would clear the first pair too.
    let path = || {
        vec![
            fuzz_move(
                (10000.079799692621, -7294.628075015637, 0.0),
                (10002.422362977799, -7295.2045747183, -1.96666786063536),
                Some(((10000.0, -7300.0), true)),
            ),
            fuzz_move(
                (9996.213818992297, -7302.902864167294, -0.08311208851930976),
                (9995.752314765545, -7290.900624614557, -0.4654088585152627),
                None,
            ),
            fuzz_move(
                (9995.752314765545, -7290.900624614557, -0.4654088585152627),
                (9996.584913468549, -7301.167226479915, -0.603203473386205),
                None,
            ),
        ]
    };
    for tol in [0.001, 0.005, 0.01] {
        assert_eq!(pairs_at(path(), tol), vec![[0, 1]], "tol {tol}");
    }
}

#[test]
fn chords_that_cross_at_one_depth_keep_the_band() {
    // Two near-tangent circle helices whose true curves pass 1e-5 mm
    // apart at one depth and never meet (review fuzz seed 101, case 88),
    // while their chords at the law's tolerance (`Move::segments3`, what
    // a post that runs arcs as chords moves along) cross at one depth.
    // The proof clears a pair only when the chords are apart too.
    let pair = || {
        vec![
            fuzz_move(
                (-41.12059062278701, -32.64024485783003, 0.0),
                (-44.311601841842844, -36.02172689238238, -0.7433020479306781),
                Some(((-39.663845, -37.211311), false)),
            ),
            fuzz_move(
                (-31.915660626353326, -32.58836509904701, -1.192522875394307),
                (-43.88059565331953, -33.7893915131376, 0.39051887040783395),
                Some(((-36.433055, -47.784314), true)),
            ),
        ]
    };
    for tol in [0.001, 0.005, 0.01, 0.1] {
        assert_eq!(pairs_at(pair(), tol), vec![[0, 1]], "tol {tol}");
    }
}

#[test]
fn a_meeting_at_one_depth_runs_the_proof_to_its_floor() {
    // A circle helix of radius 1 and a straight feed square to it that
    // meet 1e-5 apart in Z (one depth), at a fine chord tolerance: the chord reach is
    // narrow enough that the spans around the meeting halve down to the
    // proof's floor within its budget. There the proof gives up and the
    // pair keeps the band; a floor read as proven would clear it.
    let h = spiral((0.0, 0.0), (1.0, 1.0), -0.3, 0.6, true, (0.0, -0.06));
    // Off the helix's middle joint, so the chords cross properly there.
    let l = line((0.5, 1e-4, -0.02), (1.5, 1e-4, -0.04));
    for tol in [1e-6, 1e-5] {
        assert_eq!(
            pairs_at(vec![h, l], tol),
            vec![[0, 1]],
            "tol {tol}"
        );
    }
}
