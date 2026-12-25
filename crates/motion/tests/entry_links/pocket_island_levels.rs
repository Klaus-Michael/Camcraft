//! #7116: a 2D Pocket (strategy Auto, Helix entry) round a round island,
//! where the helix onto a lower level's pass start would cross the cuts of
//! that level: the pass start is entered down a column the level already
//! cut and in at depth, never by a plunge into material; the island is
//! never cut and the verifier stays clean. The issue's part, in mm.
//! Provenance: our own fixture after the issue's steps; the Prime Directive.
//! Gate map: covers camcraft_motion::machining2d (cut_column, descent_dive, entry_warn).
use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::links::Links;
use camcraft_motion::machining2d::{PocketParams, PocketStrategy, entry_warnings, pocket};
use camcraft_motion::plunge_law::{column_cleared, disc_cleared};
use camcraft_motion::verify::{Mode, ToolGeom, VerifyContext, Warning, verify};

const CX: f64 = -29.21;
const CY: f64 = 19.05;
const TOP: f64 = 18.542;
const TOOL_R: f64 = 3.175;
const ISLAND_R: f64 = 3.175;

fn rounded(w: f64, h: f64, r: f64) -> Loop {
    let mut pts = Vec::new();
    let (hw, hh) = (w / 2.0 - r, h / 2.0 - r);
    for (k, (sx, sy)) in [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)].into_iter().enumerate() {
        for j in 0..=16 {
            let t = std::f64::consts::FRAC_PI_2 * (k as f64 + f64::from(j) / 16.0);
            pts.push(Point2::new(CX + sx * hw + r * t.cos(), CY + sy * hh + r * t.sin()));
        }
    }
    Loop::new(pts).unwrap()
}

fn circle(r: f64) -> Loop {
    let pts = (0..128)
        .rev()
        .map(|k| {
            let t = std::f64::consts::TAU * f64::from(k) / 128.0;
            Point2::new(CX + r * t.cos(), CY + r * t.sin())
        })
        .collect();
    Loop::new(pts).unwrap()
}

fn region() -> Region {
    Region::new(vec![rounded(22.86, 20.32, 3.81), circle(ISLAND_R)]).unwrap()
}

fn params(strategy: PocketStrategy, entry: Entry3D, links: Links, hr: f64) -> PocketParams {
    PocketParams {
        blend_radius: None,
        links,
        tool_diameter: 2.0 * TOOL_R,
        stepover: 2.54,
        stock_to_leave: 0.0,
        clearance_z: TOP + 10.0,
        retract_z: None,
        top_z: TOP,
        bottom_z: 14.732,
        stepdown: 1.27,
        feed: 1223.0,
        plunge_feed: 300.0,
        climb: true,
        strategy,
        entry,
        helix_radius: hr,
        optimal_load: camcraft_motion::load::DEFAULT_OPTIMAL_LOAD,
        blend_turns: false,
    }
}

/// The helix radii at which the helix onto a lower pass start crosses the
/// level's cuts (1.27 mm is the issue's: its three plunges at Z 16.002 and
/// Z 14.732; 1.5875 mm adds the first level).
const RADII: [f64; 2] = [1.27, 1.5875];

fn cases() -> Vec<(String, Toolpath)> {
    let mut out = Vec::new();
    for hr in RADII {
        for (ln, l) in [("planar", Links::PLANAR), ("default", Links::default())] {
            let t = pocket(&region(), &params(PocketStrategy::Auto, Entry3D::Helix, l, hr)).expect("a legal pocket");
            out.push((format!("helix r {hr} {ln}"), t));
        }
    }
    out
}

fn column_notes(t: &Toolpath) -> Vec<&String> {
    t.notes.iter().filter(|n| n.contains("down the cut column at (") && n.contains("in at depth instead")).collect()
}

#[test]
fn lower_pass_starts_go_down_a_cut_column_not_into_material() {
    for (case, t) in cases() {
        assert!(!t.notes.iter().any(|n| n.contains("plunged into material")), "{case}: no plunge into material: {:?}", t.notes);
        assert_eq!(column_notes(&t).len(), 3, "{case}: each crossed helix is named with its stand-in: {:?}", t.notes);
        for (i, m) in t.moves.iter().enumerate().filter(|(_, m)| m.kind == MoveKind::Plunge) {
            let xy = Point2::new(m.to.x, m.to.y);
            assert!(column_cleared(&t.moves[..i], xy, m.to.z, TOOL_R), "{case}: plunge #{i} at {xy:?} Z {:.3} is into solid", m.to.z);
            let named = format!("down the cut column at ({:.3}, {:.3})", xy.x, xy.y);
            if t.notes.iter().any(|n| n.contains(&named)) {
                assert!(disc_cleared(&t.moves[..i], xy, m.to.z, TOOL_R), "{case}: the column at {xy:?} is cut for the whole disc");
            }
        }
        assert!(
            !entry_warnings(&t, false).iter().any(|w| matches!(w, Warning::StandInDive { .. })),
            "{case}: no dive into material, so no stand-in dive warning"
        );
        assert!(t.is_chained() && t.all_finite(), "{case}");
    }
}

#[test]
fn the_cut_column_entries_never_cut_the_island() {
    let tool = ToolGeom {
        radius: TOOL_R,
        nose_radius: 0.0,
        flute_len: 30.0,
        shank_radius: TOOL_R,
        shank_len: 40.0,
        holder_radius: 20.0,
        holder_len: 60.0,
    };
    let region = region();
    for (case, t) in cases() {
        for (i, m) in t.moves.iter().enumerate().filter(|(_, m)| m.kind != MoveKind::Rapid) {
            for (a, b) in m.segments3(0.001) {
                for p in [a, b].into_iter().filter(|p| p.z < TOP - 1e-6) {
                    let d = (p.x - CX).hypot(p.y - CY);
                    assert!(d >= ISLAND_R + TOOL_R - 2e-3, "{case}: move #{i} cuts the island ({d:.4} mm from its centre)");
                }
            }
        }
        let cx = VerifyContext {
            region: &region,
            stock: None,
            model: None,
            tool: &tool,
            cutter: None,
            mode: Mode::Area,
            stock_top_z: TOP,
            clearance_z: TOP + 10.0,
            stock_to_leave: 0.0,
            gouge_tol: 0.01,
            z_tol: 1e-6,
            finish_tol: None,
            fixtures: &[],
            spindle: None,
            ..Default::default()
        };
        let w = verify(&t, &cx);
        assert!(!w.iter().any(Warning::blocks_post), "{case}: the verifier is clean: {w:?}");
    }
}
