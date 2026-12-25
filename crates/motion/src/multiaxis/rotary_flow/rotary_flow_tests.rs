//! Unit law tests of the Rotary Flow kernel (#2824): every refusal
//! names its input, the pass count divides the band, and a small
//! on-model band poses and clears without gouge. The rotor fixtures
//! live in the integration binary (`tests/rotary_flow.rs`).

use super::*;
use crate::cl::{Move, MoveKind};
use crate::finishing3d::closest_pt_tri;
use crate::geometry::{cube, Point3, Triangle};

use super::super::rotary_flow_set::pass_count;
use super::super::rotary_flow_unwrap::Unwrapped;
use crate::tools::ToolKind;

const TAU: f64 = std::f64::consts::TAU;

fn p3(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

/// The ball the kernel demands (the drilling tests' own tool shape,
/// kind swapped to the ball law).
fn ball(d: f64) -> Tool {
    Tool {
        kind: ToolKind::BallNose,
        diameter: d,
        corner_r: d * 0.5,
        tip_angle: 0.0,
        thread_form: Default::default(),
        pitch: 0.0,
        pitch_min: 0.0,
        thread_hand: Default::default(),
        cutter_hand: Default::default(),
        nose_radius: 0.0,
        width: 0.0,
        flute_len: 30.0,
        shank_d: d,
        shank_len: 30.0,
        holder_d: 20.0,
        holder_len: 20.0,
        material_group: "aluminum".into(),
        center_cutting: true,
        rpm: 10_000.0,
        feed: 500.0,
        tool_material: None,
        flutes: None,
        orientation: None,
        catalog: camcraft_tools::catalog_fields::ToolCatalog::default(),
        cutting: Vec::new(),
        outline: Vec::new(),
        turning: None,
        tip_form: Default::default(),
        tip_diameter: 0.0,
        form: None,
        indexable: None,
        manual_load: false,
        max_chip_load: None,
    }
}

fn boxy() -> Vec<Triangle> {
    cube(Point3::ZERO, Point3::new(40.0, 40.0, 15.0)).facets.to_vec()
}

/// The stated axis of the box fixture: world Z through the top face.
fn axis() -> Axis {
    Axis {
        origin: p3(20.0, 20.0, 0.0),
        dir: p3(0.0, 0.0, 1.0),
    }
}

fn params<'a>(tool: &'a Tool) -> RotaryFlowParams<'a> {
    RotaryFlowParams {
        tool,
        stepover: Some(2.0),
        tolerance: 0.05,
        clearance: 35.0,
        retract: None,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        link_style: RotaryLinkStyle::Lift,
        lateral_shift: 0.0,
        pass_lead: Default::default(), lean_about_axis: false,
    }
}

/// The box's top-front edge (a convex edge, on the model).
fn front() -> Vec<Point3> {
    vec![p3(5.0, 0.0, 15.0), p3(20.0, 0.0, 15.0), p3(35.0, 0.0, 15.0)]
}

/// A chain down the front face, 5 mm below the edge, winding the same
/// way. The band lies on the front face: it advances ALONG the stated
/// axis while the passes travel round it, so every pass states a cut
/// sense (#6288). The pre-#6288 second chain lay on the top face,
/// normal to the axis, a band with no sense - see
/// `an_axis_normal_band_with_no_cut_sense_is_refused_by_name`.
fn inner() -> Vec<Point3> {
    vec![p3(5.0, 0.0, 10.0), p3(20.0, 0.0, 10.0), p3(35.0, 0.0, 10.0)]
}

#[test]
fn a_tool_that_is_not_a_ball_is_refused_by_name() {
    let mut t = ball(6.0);
    t.kind = ToolKind::EndMill;
    t.corner_r = 0.6;
    let e = rotary_flow(
        &[front(), inner()],
        &boxy(),
        &axis(),
        &params(&t),
        &AxisControl::default(),
    )
    .unwrap_err();
    assert!(format!("{e}").contains("ball-nose"), "{e}");
}

#[test]
fn no_picked_chain_is_refused_by_name() {
    // #2829: ONE chain is a legal pick (it machines the full
    // revolution as its own next lap); only the empty pick is
    // refused.
    let t = ball(6.0);
    let none: &[Vec<Point3>] = &[];
    let e = rotary_flow(none, &boxy(), &axis(), &params(&t), &AxisControl::default()).unwrap_err();
    assert!(
        format!("{e}").contains("at least one picked guide chain"),
        "{e}"
    );
}

#[test]
fn chains_that_meet_are_refused_by_name_at_the_meet() {
    // The second chain runs up the front face and back, through the
    // first chain's own middle vertex: the band pinches to a point
    // there, and the set law refuses it at that spot.
    let t = ball(6.0);
    let meeting = vec![p3(20.0, 0.0, 5.0), p3(20.0, 0.0, 15.0), p3(20.0, 0.0, 10.0)];
    let e = rotary_flow(
        &[front(), meeting],
        &boxy(),
        &axis(),
        &params(&t),
        &AxisControl::default(),
    )
    .unwrap_err();
    let msg = format!("{e}");
    assert!(msg.contains("meet or cross each other"), "{msg}");
    let at = e.location().expect("the refusal names its spot");
    assert!(
        (at.x - 20.0).abs() < 1.0 && (at.y - 0.0).abs() < 1e-6 && (at.z - 15.0).abs() < 1.0,
        "the refusal stands at {at:?}, not at the meet"
    );
}

#[test]
fn a_chain_set_that_doubles_back_is_refused_by_name() {
    // Three chains on the front face, the middle one at the HIGHEST
    // station: the second band doubles back through the first - the
    // picks are out of band order.
    let t = ball(6.0);
    let at = |z: f64| vec![p3(5.0, 0.0, z), p3(35.0, 0.0, z)];
    let e = rotary_flow(
        &[at(1.0), at(3.0), at(2.0)],
        &boxy(),
        &axis(),
        &params(&t),
        &AxisControl::default(),
    )
    .unwrap_err();
    let msg = format!("{e}");
    assert!(
        msg.contains("advance in opposite directions") && msg.contains("pick the guide chains in band order"),
        "{msg}"
    );
}

#[test]
fn an_empty_model_is_refused_by_name() {
    let t = ball(6.0);
    let e = rotary_flow(&[front(), inner()], &[], &axis(), &params(&t), &AxisControl::default())
        .unwrap_err();
    assert!(format!("{e}").contains("no model"), "{e}");
}

#[test]
fn an_off_model_chain_is_refused_by_name_at_its_spot() {
    let t = ball(6.0);
    let floating = vec![p3(5.0, 0.0, 40.0), p3(20.0, 0.0, 40.0), p3(35.0, 0.0, 40.0)];
    let e = rotary_flow(
        &[floating, inner()],
        &boxy(),
        &axis(),
        &params(&t),
        &AxisControl::default(),
    )
    .unwrap_err();
    assert!(format!("{e}").contains("stands off the model surface"), "{e}");
    assert_eq!(e.location(), Some(p3(5.0, 0.0, 40.0)));
}

#[test]
fn a_chain_point_on_the_axis_line_is_refused_by_name() {
    let t = ball(6.0);
    let through = vec![p3(5.0, 0.0, 15.0), p3(20.0, 20.0, 15.0), p3(35.0, 0.0, 15.0)];
    let e = rotary_flow(
        &[through, inner()],
        &boxy(),
        &axis(),
        &params(&t),
        &AxisControl::default(),
    )
    .unwrap_err();
    assert!(format!("{e}").contains("stands on the rotation axis line"), "{e}");
}

#[test]
fn a_degenerate_band_is_refused_by_name() {
    let t = ball(6.0);
    let e = rotary_flow(
        &[front(), front()],
        &boxy(),
        &axis(),
        &params(&t),
        &AxisControl::default(),
    )
    .unwrap_err();
    assert!(format!("{e}").contains("no width to machine"), "{e}");
}

#[test]
fn a_chain_wound_against_its_pair_is_walked_backwards() {
    // #2829: the chain direction is the feature layer's read of the
    // mesh, never the user's choice. A second pick wound against
    // the first is walked backwards - untwisting the pairing - and
    // the notes say so. The band is the one the aligned pair
    // machines.
    let t = ball(6.0);
    let mut against = inner();
    against.reverse();
    let path = rotary_flow(
        &[front(), against],
        &boxy(),
        &axis(),
        &params(&t),
        &AxisControl::default(),
    )
    .unwrap();
    assert!(path.is_chained() && path.all_finite());
    assert!(
        path.notes.iter().any(|n| n.contains("walked backwards")),
        "the notes do not state the reversal: {:?}",
        path.notes
    );
    assert!(
        path.notes.iter().any(|n| n.contains("band 1 spans")),
        "the notes do not state the band: {:?}",
        path.notes
    );
}

#[test]
fn a_stepover_at_the_scallop_ceiling_is_refused_by_name() {
    let t = ball(6.0);
    let mut q = params(&t);
    q.stepover = Some(6.0);
    let e = rotary_flow(&[], &[], &axis(), &q, &AxisControl::default()).unwrap_err();
    assert!(format!("{e}").contains("scallop ceiling"), "{e}");
}

#[test]
fn a_tolerance_at_the_scallop_ceiling_is_refused_by_name() {
    let t = ball(6.0);
    let mut q = params(&t);
    q.tolerance = 3.0; // the ball radius: half of it is the ceiling
    let e = rotary_flow(&[], &[], &axis(), &q, &AxisControl::default()).unwrap_err();
    assert!(format!("{e}").contains("scallop ceiling"), "{e}");
}

#[test]
fn a_clearance_below_the_work_is_refused_by_name() {
    let t = ball(6.0);
    let mut q = params(&t);
    q.clearance = 20.0; // the box corner stands 28.28 mm out
    let e = rotary_flow(&[front(), inner()], &boxy(), &axis(), &q, &AxisControl::default())
        .unwrap_err();
    assert!(format!("{e}").contains("does not clear"), "{e}");
}

#[test]
fn the_pass_count_divides_the_band_and_holds_its_ceiling() {
    assert_eq!(pass_count(10.0, 3.0), Ok(5));
    assert_eq!(pass_count(9.0, 3.0), Ok(4));
    assert_eq!(pass_count(0.1, 5.0), Ok(2));
    let e = pass_count(1e9, 1.0).unwrap_err();
    assert!(format!("{e}").contains("pass ceiling"), "{e}");
    let e = pass_count(1.0, 0.0).unwrap_err();
    assert!(format!("{e}").contains("collapsed"), "{e}");
}

/// FNV-1a over a canonical read of the program: every move's kind,
/// ends, feed, pose and C, then the notes - the digest the Lift-off
/// pin holds (the outline's byte-identical law: with the option off,
/// the program is the one the kernel rode before #5084).
///
/// Every float is quantized to the CL's own micron lattice
/// (`cl::lattice`) before it is formatted: the stations come from
/// `sin`/`cos`/`sqrt`, whose last bits differ between platforms, and
/// a digest over full-precision text would be a pin per OS (#5090
/// review). One micron of position and 1e-6 of a pose is far finer
/// than the chord tolerance, so a refactor that moves the program
/// still trips the pin, on every platform.
fn digest(path: &Toolpath) -> u64 {
    use crate::cl::lattice;
    let mut h: u64 = 0xcbf29ce484222325;
    let mut eat = |s: &str| {
        for b in s.as_bytes() {
            h ^= *b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
        h ^= u64::from(b'|');
        h = h.wrapping_mul(0x100000001b3);
    };
    for m in &path.moves {
        eat(format!("{:?}", m.kind).as_str());
        eat(
            format!(
                "{:.6}|{:.6}|{:.6}",
                lattice(m.from.x),
                lattice(m.from.y),
                lattice(m.from.z)
            )
            .as_str(),
        );
        eat(
            format!(
                "{:.6}|{:.6}|{:.6}",
                lattice(m.to.x),
                lattice(m.to.y),
                lattice(m.to.z)
            )
            .as_str(),
        );
        eat(format!("{:?}", m.feed.map(lattice)).as_str());
        eat(
            format!(
                "{:?}",
                m.axis.map(|a| [lattice(a[0]), lattice(a[1]), lattice(a[2])])
            )
            .as_str(),
        );
        eat(format!("{:?}", m.rotary.map(lattice)).as_str());
    }
    for n in &path.notes {
        eat(n);
    }
    h
}

fn flow_digest(chains: &[Vec<Point3>], facets: &[Triangle], q: &RotaryFlowParams<'_>) -> u64 {
    let mut path = rotary_flow(chains, facets, &axis(), q, &AxisControl::default()).unwrap();
    // #6323 changed only the exit's kind: with no stock stated it feeds
    // to the clearance point the pre-#6323 rapid reached (pinned in
    // `tests/rotary_flow/stock_exit.rs`). Read back as that rapid, the
    // band loop this digest pins stays bit for bit.
    if let Some(m) = path.moves.last_mut().filter(|m| m.kind == MoveKind::Feed) {
        m.kind = MoveKind::Rapid;
        m.feed = None;
    }
    digest(&path)
}

#[test]
fn the_lift_link_is_the_program_the_kernel_rode_before_spirals() {
    // The Lift-off regression (#5084): with `link_style: Lift` the
    // band loop is the pre-spiral code path verbatim - moves, poses,
    // feeds and notes unchanged. The digest is read off the
    // pre-spiral kernel and pinned, over values quantized to the CL's
    // micron lattice (see `digest`) - so the pin holds on every
    // platform, and a refactor that touches the Lift program breaks
    // it, never silently.
    let t = ball(6.0);
    let d = flow_digest(&[front(), inner()], &boxy(), &params(&t));
    // #6288 re-pin: the box band moved to the front face (the old
    // top-face band has no cut sense and is refused by name). This
    // digest is the pre-#6288 kernel's own on the new band (main
    // 22faa186c), where the as-picked walk is the climb walk: the Lift
    // program is bit for bit the one the kernel rode before.
    assert_eq!(d, 0x3e91745b40ab28e1, "the Lift program moved: {d:#x}");
}

#[test]
fn a_model_with_a_non_finite_facet_is_refused_by_name() {
    // The review's reproduction: one NaN facet on an otherwise valid
    // model. The radius and distance folds dropped the NaN, and the
    // kernel answered Ok.
    let t = ball(6.0);
    let mut facets = boxy();
    facets.push(Triangle::new(
        p3(f64::NAN, 0.0, 0.0),
        p3(0.0, f64::NAN, 0.0),
        p3(0.0, 0.0, f64::NAN),
    ));
    let e = rotary_flow(&[front(), inner()], &facets, &axis(), &params(&t), &AxisControl::default())
        .unwrap_err();
    let want = format!("model facet {} carries a non-finite vertex", facets.len());
    assert!(format!("{e}").contains(&want), "{e}");
}

#[test]
fn the_push_out_march_refuses_a_radius_that_cannot_advance() {
    // At a 1e16 mm radius a quarter-radius step is lost in the float
    // spacing: the march must stop by name, not repeat forever.
    use super::super::rotary_flow_pass::{ball_center, boxes_of, PushFail};
    use super::super::rotary_flow_unwrap::basis;
    let ax = Axis {
        origin: Point3::ZERO,
        dir: p3(0.0, 0.0, 1.0),
    };
    let b = basis(&ax).unwrap();
    let x = 1e16;
    let facets = vec![Triangle::new(p3(x, -1.0, 0.0), p3(x, 1.0, 0.0), p3(x, 0.0, 1.0))];
    let boxes = boxes_of(&facets);
    let got = ball_center(&ax, &b, &facets, &boxes, 0.0, 0.3, x, 1.0, 0.01, None);
    assert_eq!(got, Err(PushFail::Precision));
    // A station at a sane radius still marches and clears.
    let near = vec![Triangle::new(p3(20.0, -1.0, 0.0), p3(20.0, 1.0, 0.0), p3(20.0, 0.0, 1.0))];
    let nb = boxes_of(&near);
    let c = ball_center(&ax, &b, &near, &nb, -std::f64::consts::FRAC_PI_2, 0.3, 20.0, 1.0, 0.01, None).unwrap();
    assert!(c.x > 21.0 && c.x < 21.1, "{c:?}");
}

#[test]
fn a_small_band_poses_clears_and_opens_at_clearance() {
    let facets = boxy();
    let t = ball(6.0);
    let path = rotary_flow(
        &[front(), inner()],
        &facets,
        &axis(),
        &params(&t),
        &AxisControl::default(),
    )
    .unwrap();
    assert!(path.is_chained());
    assert!(path.all_finite());
    assert!(!path.moves.is_empty());
    // The program opens ON the clearance pose (M13.8): the first
    // record states the pose where it stands.
    let m0 = &path.moves[0];
    assert!(m0.kind == MoveKind::Rapid && m0.from == m0.to, "{m0:?}");
    let a0 = m0.axis.expect("the opening record states a pose");
    let c0 = p3(m0.to.x + a0[0] * 3.0, m0.to.y + a0[1] * 3.0, m0.to.z + a0[2] * 3.0);
    let d = c0 - axis().origin;
    let s = d.dot(axis().dir);
    let w = d - p3(0.0, 0.0, s);
    assert!(
        (w.dot(w).sqrt() - 35.0).abs() < 1e-6,
        "the opening center rides {w:?}, not the 35 mm clearance cylinder"
    );
    // The pin: every cut station's ball keeps its radius off the part.
    for m in path.moves.iter().filter(|m| m.kind != MoveKind::Rapid) {
        let a = m.axis.expect("a cut station poses");
        let c = p3(m.to.x + a[0] * 3.0, m.to.y + a[1] * 3.0, m.to.z + a[2] * 3.0);
        for f in &facets {
            let d = c - closest_pt_tri(c, &[f.a, f.b, f.c]);
            assert!(
                d.dot(d).sqrt() >= 3.0 - 1e-6,
                "a station's ball at {c:?} gouges the part by {:e}",
                3.0 - d.dot(d).sqrt()
            );
        }
    }
    assert!(
        path.notes.iter().any(|n| n.contains("band 1 spans")),
        "the notes do not state the band: {:?}",
        path.notes
    );
}

#[test]
fn the_spiral_link_never_leaves_the_cut_inside_a_band() {
    // #5084 on the box band (an open pair: the seam is the straight
    // diagonal): no retract, no index, no plunge between the passes -
    // the program opens once and exits once. With Lift the same band
    // hops at every pass.
    let facets = boxy();
    let t = ball(6.0);
    let mut q = params(&t);
    q.link_style = RotaryLinkStyle::Spiral;
    let path = rotary_flow(&[front(), inner()], &facets, &axis(), &q, &AxisControl::default())
        .unwrap();
    assert!(path.is_chained() && path.all_finite());
    let plunges = path.moves.iter().filter(|m| m.kind == MoveKind::Plunge).count();
    let rapids = path.moves.iter().filter(|m| m.kind == MoveKind::Rapid).count();
    assert_eq!(plunges, 1, "the spiral band hopped between passes: {:?}", path.notes);
    assert_eq!(rapids, 1, "the spiral band indexed between passes: {:?}", path.notes);
    // The control: the same band with Lift hops at every pass.
    let lifted = rotary_flow(&[front(), inner()], &facets, &axis(), &params(&t), &AxisControl::default())
        .unwrap();
    let lifted_plunges = lifted.moves.iter().filter(|m| m.kind == MoveKind::Plunge).count();
    assert!(lifted_plunges > 1, "the Lift control did not hop: {:?}", lifted.notes);
    // Every cut station still keeps its radius off the part, and the
    // swept-ball guard proved the whole program (the kernel's own
    // prove_path ran before this read).
    for m in path.moves.iter().filter(|m| m.kind != MoveKind::Rapid) {
        let a = m.axis.expect("a cut station poses");
        let c = p3(m.to.x + a[0] * 3.0, m.to.y + a[1] * 3.0, m.to.z + a[2] * 3.0);
        for f in &facets {
            let d = c - closest_pt_tri(c, &[f.a, f.b, f.c]);
            assert!(
                d.dot(d).sqrt() >= 3.0 - 1e-6,
                "a spiral station's ball at {c:?} gouges the part"
            );
        }
    }
}

#[test]
fn the_spiral_seam_connects_pass_end_to_next_pass_start() {
    // Lap continuity (#5084): the diagonal's last station IS the next
    // pass's first station - the cut moves chain across the seam with
    // no teleport. Read on the emitted centers: consecutive cut
    // stations never stand farther apart than the stepover's own
    // reach, seam included.
    let facets = boxy();
    let t = ball(6.0);
    let mut q = params(&t);
    q.link_style = RotaryLinkStyle::Spiral;
    let path = rotary_flow(&[front(), inner()], &facets, &axis(), &q, &AxisControl::default())
        .unwrap();
    // The last move is the exit's feed out to clearance (#6323), no cut.
    let centers: Vec<Point3> = path.moves[..path.moves.len() - 1]
        .iter()
        .filter(|m| m.kind != MoveKind::Rapid)
        .filter_map(|m| {
            let a = m.axis?;
            Some(p3(m.to.x + a[0] * 3.0, m.to.y + a[1] * 3.0, m.to.z + a[2] * 3.0))
        })
        .collect();
    // The box band divides its 5 mm width at a 2 mm stepover: 4
    // passes, 3 seams. Plunges sit between bands only, so every pair
    // of consecutive centers is one cut move apart.
    let step = 2.0f64;
    for w in centers.windows(2) {
        let d = w[0] - w[1];
        assert!(
            d.dot(d).sqrt() < 2.0 * step,
            "a seam teleported the cut: {w:?}"
        );
    }
    assert!(centers.len() >= 8, "the band stated {} stations", centers.len());
}

#[test]
fn a_seam_the_ramp_cannot_certify_is_refused_by_name() {
    // The fallback ladder's own law, read on the ramp: a seam whose
    // middle station the mesh blocks (a slot the ball cannot escape
    // within five radii, while the seam's endpoints stand clear) is
    // refused by name at the station's own spot - the caller then
    // takes the hop and the notes say so.
    use super::super::rotary_flow_ramp::flow_ramp;
    use super::super::rotary_flow_unwrap::basis;
    use super::super::radial_drop::RadialDrop;
    let ax = Axis {
        origin: Point3::ZERO,
        dir: p3(0.0, 0.0, 1.0),
    };
    let b = basis(&ax).unwrap();
    // Two synthetic tracks whose station `v` runs 0.5 -> 0.0 across
    // the seam: the blend's station at `(x, t)` stands at `v = v_a(x)`,
    // so the seam descends through the plate while both of its
    // endpoints stand clear of it.
    let track = || Unwrapped {
        th: vec![0.0, 1e-4],
        v: vec![0.5, 0.0],
        rho: vec![20.0, 20.0],
        u: vec![0.0, 1.0],
    };
    let a = track();
    let pair = track();
    // The plate: a flat slab the station's radial corridor cannot
    // leave - a 0.2 mm ball needs 0.101 mm of clear; the seam's
    // endpoints keep 0.2 and 0.3, its middle stands on the plate.
    let slab = |z: f64| {
        vec![
            Triangle::new(p3(-5.0, 10.0, z), p3(5.0, 10.0, z), p3(5.0, 60.0, z)),
            Triangle::new(p3(-5.0, 10.0, z), p3(5.0, 60.0, z), p3(-5.0, 60.0, z)),
        ]
    };
    let facets = slab(0.3);
    let boxes = boxes_of(&facets);
    let drop = RadialDrop::new(&facets, &ax, 0.1).expect("a valid kernel");
    let e = flow_ramp(&ax, &b, &facets, &boxes, &a, &pair, 1.0, 0.0, 0.0, 0.04, 0.1, 0.001, &drop)
        .err()
        .expect("the blocked seam is refused by name");
    let msg = format!("{e}");
    assert!(msg.contains("spiral seam"), "{msg}");
    assert!(e.location().is_some(), "the refusal names its spot: {msg}");
    // The same seam over a slab the whole corridor clears certifies.
    let open = slab(2.0);
    let boxes = boxes_of(&open);
    let drop = RadialDrop::new(&open, &ax, 0.1).expect("a valid kernel");
    let got = flow_ramp(&ax, &b, &open, &boxes, &a, &pair, 1.0, 0.0, 0.0, 0.04, 0.1, 0.001, &drop).unwrap();
    assert!(got.centers.len() >= 2, "the clear seam held {} stations", got.centers.len());
}

// #5273: the miter-cut cylinder. The angled end plane is the only face
// that disagrees with the stated line; the band machines the wall, the
// guard proves every move against every facet.

/// The tube along world X: square end at x = 0, the far end cut by the
/// 45-degree plane x + y = q.
fn mitered_tube(r: f64, q: f64, n: usize) -> Vec<Triangle> {
    let ring = |x: f64, j: usize| {
        let th = TAU * j as f64 / n as f64;
        Point3::new(x, r * th.cos(), r * th.sin())
    };
    let cut = |j: usize| q - r * (TAU * j as f64 / n as f64).cos();
    let mut f = Vec::new();
    for j in 0..n {
        let k = (j + 1) % n;
        let (a1, a2, b1, b2) = (ring(0.0, j), ring(0.0, k), ring(cut(j), j), ring(cut(k), k));
        f.push(Triangle::new(a1, a2, b2));
        f.push(Triangle::new(a1, b2, b1));
    }
    let (c0, cq) = (p3(0.0, 0.0, 0.0), p3(q, 0.0, 0.0));
    for j in 0..n {
        let k = (j + 1) % n;
        f.push(Triangle::new(c0, ring(0.0, k), ring(0.0, j)));
        f.push(Triangle::new(cq, ring(cut(j), j), ring(cut(k), k)));
    }
    f
}

/// A helical guide on the tube's wall: one full turn, `pitch` of axial
/// rise from `x0`, winding with the azimuth. `x0` stands in from the
/// square end so no station rides the cap's own rim.
fn wall_helix(r: f64, x0: f64, pitch: f64, n: usize) -> Vec<Point3> {
    (0..=n)
        .map(|j| {
            let th = TAU * j as f64 / n as f64;
            Point3::new(x0 + pitch * th / TAU, r * th.cos(), r * th.sin())
        })
        .collect()
}

#[test]
fn a_miter_cut_cylinder_generates_its_band() {
    // #5273: generation proceeds past the axis gate (the app resolves
    // the axis through `axis_stated::judged_any`, which now tolerates
    // the minority end plane) and the band on the wall is emitted -
    // the guard clears it against every facet, the angled end
    // included.
    let t = ball(2.0);
    let mut p = params(&t);
    p.stepover = Some(1.0);
    let facets = mitered_tube(10.0, 40.0, 16);
    let ax = Axis { origin: p3(0.0, 0.0, 0.0), dir: p3(1.0, 0.0, 0.0) };
    let chain = wall_helix(10.0, 2.0, 20.0, 16);
    let path = rotary_flow(&[chain], &facets, &ax, &p, &AxisControl::default())
        .expect("the miter-cut cylinder is a legal rotary part");
    assert!(path.moves.len() > 4, "the band emitted {} moves", path.moves.len());
}

#[test]
fn the_guard_still_refuses_a_move_that_sweeps_the_angled_end() {
    // The backstop holds: a band move whose ball sweep crosses the
    // angled end plane is refused by name, against that very facet.
    let facets = mitered_tube(10.0, 40.0, 16);
    let boxes = boxes_of(&facets);
    let path = Toolpath {
        moves: vec![Move::new(MoveKind::Feed, p3(44.0, 8.0, 1.0), p3(30.0, 8.0, 1.0), Some(500.0))],
        ..Default::default()
    };
    let e = prove_path("Rotary Flow", &path, &facets, &boxes, 6.0, 0.01).expect_err("the sweep crosses the angled face");
    let msg = format!("{e}");
    assert!(msg.contains("sweeps the ball"), "{msg}");
    assert!(e.location().is_some(), "the refusal names its spot: {msg}");
}

#[test]
fn an_axis_normal_band_with_no_cut_sense_is_refused_by_name() {
    // #6288, the safety floor: two chains on the box's top face,
    // normal to the stated axis. The radial push-out sets every ball
    // centre at the face's own station, so the tool axis, the travel
    // and the contact all lie in one plane normal to the axis: the
    // edge at the contact moves along the axis, across the travel,
    // and the band advances along the tool axis - neither climb nor
    // conventional exists. Refused by name, never posted at a guessed
    // sense (the program the kernel posted for this band before).
    let t = ball(6.0);
    let top_edge = vec![p3(5.0, 0.0, 15.0), p3(20.0, 0.0, 15.0), p3(35.0, 0.0, 15.0)];
    let top_inner = vec![p3(5.0, 5.0, 15.0), p3(20.0, 5.0, 15.0), p3(35.0, 5.0, 15.0)];
    for climb in [true, false] {
        let mut q = params(&t);
        q.climb = climb;
        let e = rotary_flow(&[top_edge.clone(), top_inner.clone()], &boxy(), &axis(), &q, &AxisControl::default())
            .unwrap_err();
        assert!(format!("{e}").contains("pass 1 of band 1 states no cut sense"), "{e}");
        assert!(e.location().is_some(), "the refusal names no station");
    }
}
