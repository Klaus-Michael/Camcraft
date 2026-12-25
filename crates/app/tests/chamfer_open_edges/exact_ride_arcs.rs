//! #6594 S3a: the arcs of an exact ride through each shipped post that can
//! write one. The proof must hold for the numbers of the program itself: each
//! written arc is read back, followed point by point, and compared with the
//! true circle. TinyG and RichAuto write an arc over half a turn as two
//! blocks, with a middle point that they round.
//!
//! Provenance: our own made-up disc and our own reader of RS-274 and Klartext
//! words; no vendor material.

use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::sync::Arc;

use camcraft_app::commands::{AddTool, CreateOperation, History, ImportModel, LoadMachine, SetStock, SetWcsOrigin};
use camcraft_app::geometry::{feature, Mesh, Point3, Triangle};
use camcraft_app::operation::{exact_ride, FeatureSel, GeoSel, OpParams, SrcRef};
use camcraft_app::schema::Toolpath;
use camcraft_app::tools::catalog;
use camcraft_app::{machine, model, posting};
use camcraft_geometry::brep_faces::{BodyKind, BodySpan, BrepEdge, BrepFace, BrepFaces, EdgeCurve, FaceSurface};
use camcraft_geometry::face_ranges::FacetRange;

use super::exact_ride::{common_dir, Doc, H, REFUSAL};
use super::{params, Side, StockShape, CONE};

/// How a shipped post writes an XY arc.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Form {
    /// One block, I and J as increments from the start.
    Increments,
    /// One block, the centre as a position.
    Position,
    /// As `Increments`, but two blocks for an arc over half a turn.
    TwoBlocks,
    /// Not a milling post, or not read: the exact ride is refused.
    Refused,
}
use Form::{Increments, Position, Refused, TwoBlocks};

/// Each shipped post. No ride holds a full circle in one move: the arc
/// fitter cuts each closed loop in two or more.
const FORMS: &[(&str, Form)] = &[
    ("Fanuc", Increments),
    ("Haas", Increments),
    ("Siemens 840D", Increments),
    ("Siemens 810M", Increments),
    ("Heidenhain", Position),
    ("Mazak", Increments),
    ("Tormach PathPilot", Increments),
    ("grblHAL", Increments),
    ("TinyG", TwoBlocks),
    ("LinuxCNC", Increments),
    ("Grbl 1.1", Increments),
    ("FluidNC", Increments),
    ("Doosan DNM", Increments),
    ("Makera Carvera", Increments),
    ("Mach4", Increments),
    ("RichAuto DSP A11", TwoBlocks),
    ("Mach3", Increments),
    ("Centroid CNC12 Mill", Increments),
    ("Heidenhain Klartext", Position),
    ("Fanuc Lathe", Refused),
    ("Haas Lathe", Refused),
    ("Tormach PathPilot Lathe", Refused),
    ("Siemens Sinumerik Lathe", Refused),
    ("Centroid CNC12 Lathe", Refused),
    ("Doosan Puma Lathe", Refused),
    ("Tormach PathPilot Plasma", Refused),
    ("Generic ISO Wire EDM", Refused),
    ("Sodick Wire EDM (Mark 21)", Refused),
    ("Sodick Wire EDM (LN2W)", Refused),
    ("Agie Wire EDM (AgieVision)", Refused),
    ("G-EDM Wire EDM", Refused),
    ("Brother HS Wire EDM", Refused),
    ("Sinker EDM (ISO)", Refused),
    ("Grbl 1.1 Laser", Refused),
];

/// The top rim. With both centres the same: a circle from the angle `seam`,
/// or only `turn` of it and a line that closes it (degrees). Else a slot with
/// a half circle about each centre. The work offset is the document's origin,
/// or the one of the stock. With `halves`, the generated ride round a circle is
/// replaced by two half turns that start at the angle `seam`.
#[derive(Debug, Clone, Copy)]
struct Rim {
    c: [[f64; 2]; 2],
    r: f64,
    seam: f64,
    turn: f64,
    zero: bool,
    halves: bool,
}

impl Rim {
    /// The sides, anticlockwise: the centre, the angle at the start and the
    /// turn of an arc, or the two ends of a line.
    fn sides(&self) -> Vec<(EdgeCurve, [[f64; 2]; 2])> {
        let [a, b] = self.c;
        let on = |c: [f64; 2], t: f64| [c[0] + self.r * t.cos(), c[1] + self.r * t.sin()];
        let arc = |c: [f64; 2], start: f64, sweep: f64| {
            let curve = EdgeCurve::Circle { center: [c[0], c[1], H], axis: [0.0, 0.0, 1.0], x: [1.0, 0.0, 0.0], radius: self.r, start, sweep };
            (curve, [on(c, start), if sweep == TAU { on(c, start) } else { on(c, start + sweep) }])
        };
        let line = |p: [f64; 2], q: [f64; 2]| (EdgeCurve::Line { a: [p[0], p[1], H], b: [q[0], q[1], H] }, [p, q]);
        if a == b {
            let whole = arc(a, self.seam.to_radians(), self.turn.to_radians());
            let [p, q] = whole.1;
            let close = (self.turn < 360.0).then(|| line(q, p));
            return [whole].into_iter().chain(close).collect();
        }
        let t = (b[1] - a[1]).atan2(b[0] - a[0]);
        let (low, high) = (t - FRAC_PI_2, t + FRAC_PI_2);
        vec![line(on(a, low), on(b, low)), arc(b, low, PI), line(on(b, high), on(a, high)), arc(a, high, PI)]
    }
}

/// A solid on z 0 to H whose top rim is `rim`, each edge with that gap.
fn solid(rim: Rim, gap: f64) -> Doc {
    const N: usize = 96;
    let sides = rim.sides();
    // The corners of the mesh, each with the side that starts or runs there.
    let mut at: Vec<([f64; 2], usize)> = Vec::new();
    for (k, (curve, ends)) in sides.iter().enumerate() {
        at.push((ends[0], k));
        if let EdgeCurve::Circle { center, radius, start, sweep, .. } = curve {
            let n = (N as f64 * sweep / TAU).round() as usize;
            at.extend((1..n).map(|i| start + sweep * i as f64 / n as f64).map(|t| ([center[0] + radius * t.cos(), center[1] + radius * t.sin()], k)));
        }
    }
    let n = at.len();
    let p = |i: usize, z: f64| Point3::new(at[i % n].0[0], at[i % n].0[1], z);
    let mid = [0, 1].map(|k| at.iter().map(|q| q.0[k]).sum::<f64>() / n as f64);
    let hub = |z: f64| Point3::new(mid[0], mid[1], z);
    let mut faces: Vec<Vec<Triangle>> = vec![
        (0..n).map(|i| Triangle::new(hub(H), p(i, H), p(i + 1, H))).collect(),
        (0..n).map(|i| Triangle::new(hub(0.0), p(i + 1, 0.0), p(i, 0.0))).collect(),
    ];
    faces.extend((0..sides.len()).map(|k| {
        (0..n)
            .filter(|i| at[*i].1 == k)
            .flat_map(|i| [Triangle::new(p(i, 0.0), p(i + 1, 0.0), p(i + 1, H)), Triangle::new(p(i, 0.0), p(i + 1, H), p(i, H))])
            .collect()
    }));
    let (mut facets, mut ranges) = (Vec::new(), Vec::new());
    for (face, t) in (0_u32..).zip(&faces) {
        let from = facets.len();
        facets.extend(t.iter().copied());
        ranges.push(FacetRange { start: from, end: facets.len(), face });
    }
    let mut edges = Vec::new();
    for (z, cap) in [(H, 0_u32), (0.0, 1)] {
        for (wall, (curve, ends)) in (2_u32..).zip(&sides) {
            let mut curve = curve.clone();
            match &mut curve {
                EdgeCurve::Circle { center, .. } => center[2] = z,
                EdgeCurve::Line { a, b } => (a[2], b[2]) = (z, z),
                _ => {}
            }
            edges.push(BrepEdge { curve, faces: vec![cap, wall], seam: false, tolerance: 0.01, gap_mm: Some(gap), ends: ends.map(|e| [e[0], e[1], z]) });
        }
    }
    let rows: Vec<BrepFace> = (0..faces.len() as u32)
        .map(|f| BrepFace { surface: FaceSurface::Other, forward: true, edges: (0..edges.len() as u32).filter(|e| edges[*e as usize].faces.contains(&f)).collect(), body: 0 })
        .collect();
    let bodies = vec![BodySpan { kind: BodyKind::Solid, facets: 0..facets.len(), faces: 0..faces.len(), edges: 0..edges.len() }];
    let table = BrepFaces { ranges, faces: rows, edges, bodies, chord_mm: 0.012 };
    let (w, mut h) = (camcraft_app::world::new_world(), History::default());
    let cmd = ImportModel::from_mesh("part", Mesh::from_facets(facets))
        .with_fidelity(Some(0.012))
        .with_brep_faces(Some(Arc::new(table)));
    h.execute(&w, cmd);
    h.execute(&w, SetStock::new(&w, StockShape::FromModel { source: "part".into() }, Default::default()).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == CONE).map(|(_, t)| t).expect("catalog cone");
    let tool = camcraft_app::tools::Tool { rpm: 3500.0, ..tool };
    h.execute(&w, AddTool::new(&w, CONE, tool).expect("tool"));
    if rim.zero {
        h.execute(&w, SetWcsOrigin::new(&w, Default::default()).expect("origin"));
    }
    Doc { w, h }
}

/// The chamfer of the rim, the cutter clockwise round it or not.
fn chamfer(rim: Rim, gap: f64, climb: bool) -> Doc {
    chamfer_on(None, rim, gap, climb)
}

/// The same, on the shipped machine `mill`.
fn chamfer_on(mill: Option<&str>, rim: Rim, gap: f64, climb: bool) -> Doc {
    let mut d = solid(rim, gap);
    if let Some(m) = mill {
        let mch = machine::parse_mch(posting::builtin_machine_text(m).expect("shipped")).expect("the machine reads");
        d.h.execute(&d.w, LoadMachine::new(&d.w, m.into(), Some(mch)).expect("load"));
    }
    let f = model::features_of(&d.w, &model::find_by_name(&d.w, "part").expect("part")).expect("features");
    let picks: Vec<GeoSel> = feature::chains(&f)
        .iter()
        .filter(|c| feature::chain_points(&f, c).iter().all(|p| (p[2] - H).abs() < 1e-6))
        .map(|c| GeoSel { entity: "part".into(), feature: FeatureSel::Chain(c.id) })
        .collect();
    let mut p = params();
    if let OpParams::Chamfer2D { climb: c, side, .. } = &mut p {
        (*c, *side) = (climb, Side::Auto);
    }
    d.h.execute(&d.w, CreateOperation::new(&d.w, "CHM", CONE, SrcRef::Selection(picks), p).expect("create"));
    d.generate();
    if rim.halves {
        two_halves(&d, rim);
    }
    d
}

/// Puts two half turns in the place of the arcs of the cached path.
fn two_halves(d: &Doc, rim: Rim) {
    let op = model::find_by_name(&d.w, "CHM").expect("op");
    let t = model::toolpath_of(&d.w, &op).expect("path");
    let mut path = t.path;
    let t0 = rim.seam.to_radians();
    let [near, far] = [t0, t0 + PI].map(|t| [rim.c[0][0] + rim.r * t.cos(), rim.c[0][1] + rim.r * t.sin()]);
    let first = path.moves.iter().position(|m| m.arc.is_some()).expect("an arc");
    let last = path.moves.iter().rposition(|m| m.arc.is_some()).expect("an arc");
    let (mut one, was) = (path.moves[first], path.moves[first].from);
    if let Some(a) = &mut one.arc {
        (a.center.x, a.center.y) = (rim.c[0][0], rim.c[0][1]);
    }
    let mut two = one;
    for (q, v) in [(&mut one.from, near), (&mut one.to, far), (&mut two.from, far), (&mut two.to, near)] {
        (q.x, q.y) = (v[0], v[1]);
    }
    path.moves.splice(first..=last, [one, two]);
    for q in path.moves.iter_mut().flat_map(|m| [&mut m.from, &mut m.to]).filter(|q| q.x == was.x && q.y == was.y) {
        (q.x, q.y) = (near[0], near[1]);
    }
    op.entity_view(&d.w).set(Toolpath::new(path, t.warnings));
}

/// One written arc, mm: start, end, centre, anticlockwise.
type Written = ([f64; 2], [f64; 2], [f64; 2], bool);

/// The number of the word `letter` in a block: a letter that no letter
/// stands before, then a number.
fn word(block: &str, letter: char) -> Option<f64> {
    let b: Vec<char> = block.chars().collect();
    (0..b.len()).filter(|i| b[*i] == letter && (*i == 0 || !b[i - 1].is_ascii_alphabetic())).find_map(|i| {
        let n: String = b[i + 1..].iter().skip_while(|c| **c == '=').take_while(|c| c.is_ascii_digit() || "+-.".contains(**c)).collect();
        n.parse().ok()
    })
}

/// The arcs of a program in mm.
fn arcs(program: &str, form: Form) -> Vec<Written> {
    let (mut at, mut centre, mut mode, mut out) = ([f64::NAN; 2], [f64::NAN; 2], 0, Vec::new());
    for line in program.lines() {
        let line = line.split(['(', ';']).next().unwrap_or_default();
        // A block in machine coordinates, or the first block's name.
        if ["G53", "G28", "G30", "G91", "SUPA", "M91", "BLK FORM", "PGM"].iter().any(|w| line.contains(w)) {
            continue;
        }
        let xy = [word(line, 'X'), word(line, 'Y')];
        if line.contains("CC ") {
            centre = [xy[0].unwrap_or(centre[0]), xy[1].unwrap_or(centre[1])];
            continue;
        }
        let turns = line.contains("DR+") || line.contains("DR-");
        mode = match word(line, 'G') {
            _ if line.contains("DR+") => 3,
            _ if line.contains("DR-") => 2,
            Some(g @ 0.0..=3.0) => g as i32,
            _ if line.contains(" L ") => 1,
            _ => [(" G0 ", 0), (" G1 ", 1), (" G2 ", 2), (" G3 ", 3), (" G02 ", 2), (" G03 ", 3)]
                .iter()
                .find(|(w, _)| format!(" {line} ").contains(w))
                .map_or(mode, |(_, m)| *m),
        };
        let to = [xy[0].unwrap_or(at[0]), xy[1].unwrap_or(at[1])];
        let ij = [word(line, 'I'), word(line, 'J')];
        if form == Position && !turns {
            centre = [ij[0].unwrap_or(centre[0]), ij[1].unwrap_or(centre[1])];
        }
        if mode >= 2 && (xy[0].is_some() || xy[1].is_some()) {
            let c = if form == Position { centre } else { [at[0] + ij[0].unwrap_or(0.0), at[1] + ij[1].unwrap_or(0.0)] };
            out.push((at, to, c, mode == 3));
        }
        at = to;
    }
    out
}

/// The farthest that the written arc goes from its circle of `rim`, and how far
/// it turns. The radius runs evenly from the one at the start to the one at
/// the end.
fn follow((a, b, c, ccw): Written, rim: Rim) -> (f64, f64) {
    let (u, v) = ([a[0] - c[0], a[1] - c[1]], [b[0] - c[0], b[1] - c[1]]);
    let (t0, t1) = (u[1].atan2(u[0]), v[1].atan2(v[0]));
    let turn = if ccw { (t1 - t0).rem_euclid(TAU) } else { -(t0 - t1).rem_euclid(TAU) };
    let (r0, r1) = (u[0].hypot(u[1]), v[0].hypot(v[1]));
    let off = |o: [f64; 2]| (0..=4000).map(|i| f64::from(i) / 4000.0).fold(0.0_f64, |m, s| {
        let (t, r) = (t0 + turn * s, r0 + (r1 - r0) * s);
        m.max(((c[0] + r * t.cos() - o[0]).hypot(c[1] + r * t.sin() - o[1]) - rim.r).abs())
    });
    (off(rim.c[0]).min(off(rim.c[1])), turn)
}

#[test]
fn each_shipped_post_is_on_the_list_with_its_arc_form() {
    // A new post: read how it writes an arc over half a turn, then add it.
    let shipped = posting::shipped_posts().expect("the shipped posts");
    for (name, text) in shipped {
        let form = FORMS.iter().find(|(n, _)| n == name).unwrap_or_else(|| panic!("{name}: no arc form is stated")).1;
        assert_eq!(exact_ride::unjudged(Some(name)).is_none(), form != Refused, "{name}: {form:?}");
        // The two that cut an arc in blocks do it in a loop over the parts.
        let body = text.split("function onCircular").nth(1).and_then(|t| t.split("\n}").next()).unwrap_or_default();
        if form != Refused {
            assert_eq!(body.contains("for (var i = 1; i <=") || body.contains("for (var k = 1; k <="), form == TwoBlocks, "{name}");
        }
    }
    assert_eq!(shipped.len(), FORMS.len(), "each post one time");
    assert!(exact_ride::unjudged(Some("A new post")).is_some(), "a post that nobody read");
    assert!(exact_ride::unjudged(None).is_some(), "a script of the user's own");
}

/// Ridden in two half turns, the first is written a hair over half a turn.
/// RichAuto then writes it in two blocks that go 0.0016 mm off; in one block it
/// is 0.0010 mm off.
const HALVES: Rim = Rim { c: [[13.527_4, 21.050_4]; 2], r: 3.05, seam: -41.130_4, turn: 360.0, zero: true, halves: true };
/// An edge just under half a turn: the generator rides it in one arc, and the
/// rounding takes that arc over half a turn, so TinyG writes two blocks.
const UNDER: Rim = Rim { c: [[20.191_4, 18.311_6]; 2], r: 3.078_7, seam: 53.979_2, turn: 179.982_353_800_134_77, zero: true, halves: false };
/// A circle with a work offset that is not on whole micrometres.
const CIRCLE: Rim = Rim { c: [[-8.123_4, 4.567_8]; 2], r: 11.111_1, seam: 100.0, turn: 360.0, zero: false, halves: false };

#[test]
fn the_proof_holds_for_the_arcs_of_each_post() {
    let mut over = [0, 0];
    for (rim, climb, turn) in [(HALVES, true, TAU), (UNDER, true, PI), (CIRCLE, false, TAU)] {
        let gap = 0.004;
        let d = chamfer(rim, gap, climb);
        let ridden = d.why().unwrap_or_else(|e| panic!("{rim:?}: {e}"));
        let mut plain = 0;
        for (name, form) in FORMS.iter().filter(|(_, f)| *f != Refused) {
            let case = format!("{name}, {rim:?}");
            // This post asks for the machine whose control it knows.
            let other = (*name == "Heidenhain Klartext").then(|| chamfer_on(Some("Fehlmann Picomax 55 (iTNC 530)"), rim, gap, climb));
            let d = other.as_ref().unwrap_or(&d);
            let cps = posting::builtin_post_text(name).expect("shipped");
            let file = common_dir().join(format!("arcs_{}.nc", name.replace([' ', '.'], "_")));
            let program = posting::post_script(&d.w, &file, cps).unwrap_or_else(|e| panic!("{case}: {e}")).program;
            let all = arcs(&program, *form);
            let turned: f64 = all.iter().map(|a| follow(*a, rim).1.abs()).sum();
            assert!((turned - turn).abs() < 0.01, "{case}: {turned} rad in {} arcs\n{program}", all.len());
            let off = all.iter().map(|a| follow(*a, rim).0).fold(0.0, f64::max);
            // 0.0005 mm: the half digit of the height is in the bound too.
            assert!(off + gap + 0.000_5 <= ridden.within_mm + 1e-9, "{case}: {off} mm off, the header says {}", ridden.within_mm);
            match form {
                TwoBlocks => over[usize::from(*name == "TinyG")] += usize::from(all.len() > plain),
                _ => plain = if plain == 0 { all.len() } else { plain },
            }
            assert!(*form == TwoBlocks || all.len() == plain, "{case}: {} blocks, {plain} in the others", all.len());
        }
    }
    assert!(over[0] > 0 && over[1] > 0, "RichAuto and TinyG wrote an arc in two blocks: {over:?}");
}

#[test]
fn a_ride_that_only_the_two_blocks_take_over_the_budget_is_refused() {
    // In one block the whole is 0.00999 mm, in two blocks 0.01006 mm.
    let d = chamfer(HALVES, 0.008_45, true);
    assert_eq!(d.why(), Err("a feed is not proved on the exact edge"));
    assert_eq!(d.refusal().as_deref(), Some(REFUSAL));
    assert!(chamfer(HALVES, 0.007, true).why().is_ok(), "a smaller gap leaves room for it");
}
