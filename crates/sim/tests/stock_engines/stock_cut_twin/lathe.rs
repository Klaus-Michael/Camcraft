//! Turning moves on the cut twin (#2628 S4, the lathe part): the
//! one-sided law for the nose, a blade and a thread, on a spindle along
//! +X and on one tilted in XZ, straight and on a meridian arc; the form
//! crown past the kernel's hull, a skewed chord and a lathe arc's
//! pieces, each by name.
//! Provenance: this codebase's own f64 field cut (`Sweep::Lathe`) as
//! the reference; nothing from vendor binaries.
//! Gate map: covers camcraft_sim::stock_sim::cut_twin_lathe and
//! camcraft_sim::stock_sim::cut_twin_work.
use super::*;
use camcraft_sim::stock_sim::{LatheAxis, LatheProfile};

/// A spindle along +X through the block's mid line (y 8, z 4).
pub(super) fn x_axis() -> LatheAxis {
    LatheAxis::new(p(0.0, 8.0, 4.0), [1.0, 0.0, 0.0]).expect("the axis")
}

/// A spindle tilted 45 degrees in XZ through (0, 8, 0).
fn tilted_axis() -> LatheAxis {
    LatheAxis::new(p(0.0, 8.0, 0.0), [1.0, 0.0, 1.0]).expect("the axis")
}

/// The point at `station` along `ax` and `r` out along `side` (a unit
/// vector normal to the axis).
fn at(ax: &LatheAxis, station: f64, r: f64, side: [f64; 3]) -> Point3 {
    let (o, d) = (ax.origin(), ax.dir());
    p(
        o.x + station * d[0] + r * side[0],
        o.y + station * d[1] + r * side[1],
        o.z + station * d[2] + r * side[2],
    )
}

/// A turning pass in one meridian: a long pass along the axis at
/// radius 3, a plunge from 4 to 1.5, a taper out to 3.5, and a rapid.
pub(super) fn turning(ax: &LatheAxis, side: [f64; 3]) -> Vec<Move> {
    let mut rapid = feed(at(ax, 1.0, 6.0, side), at(ax, 14.0, 6.0, side));
    rapid.kind = MoveKind::Rapid;
    vec![
        feed(at(ax, 2.0, 3.0, side), at(ax, 12.0, 3.0, side)),
        feed(at(ax, 7.0, 4.0, side), at(ax, 7.0, 1.5, side)),
        feed(at(ax, 7.0, 1.5, side), at(ax, 10.0, 3.5, side)),
        rapid,
    ]
}

pub(super) const NOSE: LatheProfile = LatheProfile::Nose { radius: 1.5 };
pub(super) const BLADE: LatheProfile = LatheProfile::Blade {
    width: 2.0,
    corner: 0.3,
    height: 3.0,
};
pub(super) const THREAD: LatheProfile = LatheProfile::Thread {
    width: 0.4,
    angle: 60.0,
    height: 3.0,
};

/// The turning tool of `profile` on the +X spindle.
pub(super) fn tool(profile: LatheProfile) -> SdfTool {
    SdfTool::Lathe {
        profile,
        axis: x_axis(),
    }
}

/// The one-sided law on a turning program, the f64 field cut at the
/// playback's chord tolerance (a quarter cell, `simulate_lathe_profile`)
/// as the reference: never more removal, a lag inside the f32 bound.
fn lathe_parity(profile: LatheProfile, axis: LatheAxis, moves: &[Move]) {
    let tool = SdfTool::Lathe { profile, axis };
    let (mut f, meta) = block();
    f.subtract_batch(moves, &tool, (meta.cell * 0.25).max(1e-9))
        .expect("the f64 cut");
    let want = pack_cut(&f, &meta);
    let got = twin_cut(moves, &tool, &meta).expect("the twin cuts");
    let cap = meta.cap as f32;
    // the meridian split adds TWIN_TILT_ULPS to the margin: 144 eps of a
    // 64 mm scale covers twice it with room
    let tol = 144.0 * f32::EPSILON * 64.0 + 1e-4;
    let (mut claimed, mut deep) = (0, 0);
    for (n, (g, w)) in got.iter().zip(want.iter()).enumerate() {
        assert!(g.is_finite() && w.is_finite(), "texel {n}: {g} / {w}");
        let (g, w) = (g.max(-cap), w.max(-cap));
        assert!(
            g <= w,
            "{profile:?}: texel {n}: the twin removes more than the f64 cut: {g} > {w}"
        );
        assert!(
            g >= w - tol,
            "{profile:?}: texel {n}: the twin lags the f64 cut by more than {tol}: {g} < {w}"
        );
        claimed += usize::from(w > -cap);
        deep += usize::from(w >= 1.0);
    }
    assert!(
        claimed > 500 && deep > 100,
        "{profile:?}: {claimed} claimed and {deep} deep texels"
    );
}

#[test]
fn every_lathe_twin_never_removes_more_than_the_f64_cut() {
    for profile in [NOSE, BLADE, THREAD] {
        lathe_parity(profile, x_axis(), &turning(&x_axis(), [0.0, 0.0, 1.0]));
    }
}

#[test]
fn every_lathe_twin_keeps_the_law_on_a_tilted_spindle() {
    // the meridian through +Y, normal to the tilted axis
    for profile in [NOSE, BLADE, THREAD] {
        lathe_parity(
            profile,
            tilted_axis(),
            &turning(&tilted_axis(), [0.0, 1.0, 0.0]),
        );
    }
}

/// A meridian arc (XZ, about the +X spindle): the twin cuts the field's
/// own chords at the same tolerance, so no arc margin is added.
#[test]
fn a_meridian_arc_is_cut_as_the_fields_own_chords() {
    let ax = x_axis();
    let arc_move = Move {
        arc: Some(ArcMove {
            center: Point2::new(8.0, 4.0),
            ccw: false,
            plane: ArcPlane::Xz,
        }),
        ..feed(p(4.0, 8.0, 8.0), p(12.0, 8.0, 8.0))
    };
    let moves = [arc_move];
    let (_, meta) = block();
    let work = twin_work(
        &moves,
        &SdfTool::Lathe {
            profile: NOSE,
            axis: ax,
        },
        &meta,
    )
    .expect("the work list");
    assert!(
        work.chords.len() > 4 && work.chords.iter().all(|c| c.extra == 0.0),
        "{} chords",
        work.chords.len()
    );
    for profile in [NOSE, BLADE] {
        lathe_parity(profile, ax, &moves);
    }
}

#[test]
fn a_form_crown_past_the_hull_and_a_skewed_chord_refuse_by_name() {
    let ax = x_axis();
    let crown = SdfTool::Lathe {
        profile: LatheProfile::Form {
            width: 2.0,
            crown: 3.0,
            height: 3.0,
        },
        axis: ax,
    };
    let err = twin_refusal(&turning(&ax, [0.0, 0.0, 1.0]), &crown)
        .expect_err("a fine crown")
        .to_string();
    assert!(err.contains("form crown stays on the field"), "{err}");
    // a chord from the +Z meridian to the +Y one sweeps a hyperboloid
    let skew = [feed(
        at(&ax, 2.0, 3.0, [0.0, 0.0, 1.0]),
        at(&ax, 8.0, 3.0, [0.0, 1.0, 0.0]),
    )];
    let (_, meta) = block();
    let err = twin_work(
        &skew,
        &SdfTool::Lathe {
            profile: NOSE,
            axis: ax,
        },
        &meta,
    )
    .expect_err("a skewed chord")
    .to_string();
    assert!(err.contains("skewed"), "{err}");
}

/// A playback whose one op turns `turning()` with the blade about the
/// +X spindle hands it to the layer, which shows the twin's cut at each
/// seek and for the move in flight.
#[test]
fn a_playback_hands_the_turning_op_to_the_layer() {
    use camcraft_sim::play::{FieldPlay, PlayInputs, PlayOpPlan};
    use camcraft_sim::stock_sim::LathePlan;
    let moves = turning(&x_axis(), [0.0, 0.0, 1.0]);
    let op = PlayOpPlan {
        name: "Turn".into(),
        moves: moves.clone(),
        radius: 1.0,
        ball: false,
        cone: None,
        corner: None,
        drill: false,
        rotary: None,
        lathe: Some(LathePlan {
            profile: BLADE,
            axis: x_axis(),
        }),
        undercut: None,
    };
    let inputs = PlayInputs {
        stock_facets: cube(p(0.0, 0.0, 0.0), p(16.0, 16.0, 8.0)).facets.to_vec(),
        ops: vec![op],
        cell: 0.7,
        part: None,
        tol: Ok(0.01),
        rest: Vec::new(),
        clock: || std::time::Duration::ZERO,
    };
    let mut play = FieldPlay::from_seed(inputs).expect("the playback builds");
    let meta = pack_field(play.view().stock.field().expect("a field"))
        .expect("packs")
        .meta;
    let kept = play
        .set_layer(meta.clone(), cpu_layer_cutter())
        .expect("the layer mode");
    assert!(kept.is_empty(), "the turning op is the layer's: {kept:?}");
    let tool = tool(BLADE);
    let bits = |v: &[f32]| v.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
    for k in [1, 2, moves.len()] {
        play.seek_to(k, 0.0).expect("the seek");
        let got = play
            .layer_frame()
            .expect("a frame")
            .expect("the layer is on");
        let want = twin_cut(&moves[..k], &tool, &meta).expect("the twin");
        assert_eq!(bits(&got), bits(&want), "the layer at {k}");
    }
    let k = 2; // the taper out, half travelled
    play.seek_to(k, 0.5).expect("the seek");
    let got = play
        .layer_frame()
        .expect("a frame")
        .expect("the layer is on");
    let mut with = moves[..k].to_vec();
    with.push(partial_move(&moves[k], 0.5).expect("a part"));
    assert_eq!(
        bits(&got),
        bits(&twin_cut(&with, &tool, &meta).expect("the twin")),
        "the move in flight"
    );
}
