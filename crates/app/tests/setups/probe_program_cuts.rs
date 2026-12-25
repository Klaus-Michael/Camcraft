//! #8770: the setup probe counts the cuts that the simulation cuts: not one of a
//! suppressed operation, and not one of a setup on another machine.
//! Gate map: covers app::rest::standing_stock and app::operation::job.
//! Provenance: our own blocks, our own numbers.

use super::*;
use camcraft_app::commands::{EditOperationParams, SetSetupMachine};
use camcraft_app::posting::post_mounts_script;

fn suppress(world: &World, h: &mut History, name: &str) {
    h.execute(world, EditOperationParams::with_suppressed(world, name, true).expect("suppress"));
}

fn generate(world: &World, h: &mut History, name: &str) -> Result<(), String> {
    GenerateOperation::new(world, name).map(|c| h.execute(world, c)).map_err(|e| e.to_string())
}

/// The height that the files of all machines correct the work offset to.
fn mounted(world: &World) -> Result<f64, String> {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!("camcraft-8770-{}-{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    std::fs::create_dir_all(&dir).expect("a folder");
    let files = post_mounts_script(world, &dir.join("job.nc"), builtin_post_text("Fanuc").expect("fanuc"));
    let _ = std::fs::remove_dir_all(&dir);
    let text: String = files?.into_iter().map(|f| f.posted.program).collect();
    let z = text.split("#190=#102-").nth(1).expect("the probe corrects Z").lines().next().unwrap_or_default().trim();
    Ok(z.parse().unwrap_or_else(|e| panic!("{z}: {e}")))
}

fn second_machine(world: &World, h: &mut History, setup: &str, on: bool) {
    if camcraft_app::setup_mount::own_machine(world, Some(setup)).is_some() != on {
        let other = camcraft_app::machine::Machine { model: "Second".into(), ..Default::default() };
        let mount = on.then(|| ("second.mch".to_owned(), Some(other)));
        h.execute(world, SetSetupMachine::new(world, setup, mount).expect("the machine"));
    }
}

/// The cut of Setup1 goes out of the program after the probe was generated, and
/// before it.
#[test]
fn a_suppressed_cut_is_not_in_the_height() {
    let (world, mut h) = two(Some(15.0), StockSource::Own);
    assert_eq!(expects(&world, &mut h), Ok(15.0));
    suppress(&world, &mut h, "Face1");
    assert_ne!(status(&world, "ProbeWCS1"), OpStatus::Ok, "the height of a cut that is gone");
    assert!(posted(&world).is_err(), "the old height is held");
    assert_eq!(expects(&world, &mut h), Ok(20.0));

    // Setup2 cuts beside the centre, and Setup3 takes what it leaves.
    let (world, mut h) = two(Some(15.0), StockSource::Own);
    off(&world, &mut h);
    suppress(&world, &mut h, "Face1");
    add_tool(&world, &mut h, "DR-0400");
    h.execute(&world, CreateOperation::new(&world, "Drill2", "DR-0400", SrcRef::Stock, one_hole()).expect("drill"));
    generate(&world, &mut h, "Drill2").expect("generates");
    third(&world, &mut h);
    assert_eq!(expects(&world, &mut h), Ok(20.0));
}

/// Setup2 is on another machine with its own stock: it starts on that block,
/// also when it cuts after the probe.
#[test]
fn a_cut_on_another_machine_is_not_in_the_height() {
    for cuts in [false, true] {
        let (world, mut h) = two(Some(15.0), StockSource::Own);
        second_machine(&world, &mut h, "Setup2", true);
        if cuts {
            h.execute(&world, CreateOperation::new(&world, "Face2", "EM-0400-2FL", SrcRef::Stock, face(19.0, 45.0)).expect("face"));
            generate(&world, &mut h, "Face2").expect("generates");
        }
        generate(&world, &mut h, "ProbeWCS1").expect("the probe");
        assert_eq!(mounted(&world), Ok(20.0), "cuts={cuts}");
    }
}

/// Setup3 stands the part on its side. The probe goes to the middle of what
/// stands there, with a clip on the way as with a carried stock.
#[test]
fn after_a_turn_the_probe_goes_to_the_middle_of_what_stands() {
    let heights = [StockSource::FromPrevious, StockSource::Own].map(|source| {
        let (world, mut h) = two(Some(8.0), source);
        off(&world, &mut h);
        let part = camcraft_app::geometry::cube(Point3::new(-25.0, -25.0, 0.0), Point3::new(25.0, 25.0, 5.0));
        h.execute(&world, ImportModel::from_mesh("part", part));
        pick(&world, &mut h, "Setup2", source);
        let long = camcraft_app::tools::Tool { flute_len: 40.0, ..catalog_tool("DR-0400") };
        h.execute(&world, AddTool::new(&world, "LONG", long).expect("a long drill"));
        let mut hole = one_hole();
        if let OpParams::Drill { holes, .. } = &mut hole {
            (holes[0].entry_z, holes[0].floor_z) = (8.0, 6.0);
        }
        h.execute(&world, CreateOperation::new(&world, "Drill2", "LONG", SrcRef::Stock, hole).expect("drill"));
        generate(&world, &mut h, "Drill2").expect("generates");
        next(&world, &mut h, "Setup2", "Setup3", None);
        h.execute(&world, AlignPartToSetup::angles(&world, "Setup3", [90.0, 0.0, 0.0]).expect("on its side"));
        pick(&world, &mut h, "Setup3", StockSource::FromPrevious);
        h.execute(&world, SetSetupWorkOffset::new(&world, "Setup3", Some(2)).expect("G56"));
        h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup3"), true).expect("the probe"));
        expects(&world, &mut h)
    });
    assert!(heights[0].is_ok(), "{heights:?}");
    assert_eq!(heights[0], heights[1]);
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Cut {
    None,
    Cuts,
    Suppressed,
    NotGenerated,
}

/// Setup1 (a Face to 19.5) to Setup2 (a Face to 19) to the probe of Setup3: each
/// state of both cuts x how Setup2 holds the part x its stock x the stock of
/// Setup3. The probe has the height that stands, or the post is held. When the
/// cuts go out of the program after the probe, too.
fn table(second: bool, third: bool) {
    let states = [Cut::None, Cut::Cuts, Cut::Suppressed, Cut::NotGenerated];
    let (mut bad, mut rows, mut right) = (Vec::new(), 0, 0);
    for (cut1, cut2, turn, source2, source3) in states.into_iter().flat_map(|a| states.map(|b| (a, b))).flat_map(|(a, b)| {
        [false, true].into_iter().flat_map(move |t| {
            [StockSource::Own, StockSource::FromPrevious].into_iter().flat_map(move |s| [StockSource::Own, StockSource::FromPrevious].map(|u| (a, b, t, s, u)))
        })
    }) {
        let (world, mut h) = two(None, source2);
        if turn { turned(&world, &mut h, source2) } else { off(&world, &mut h) }
        next(&world, &mut h, "Setup2", "Setup3", Some(source3));
        second_machine(&world, &mut h, "Setup2", second);
        second_machine(&world, &mut h, "Setup3", third);
        let cuts = [("Face1", "Setup1", 19.5, cut1), ("Face2", "Setup2", 19.0, cut2)];
        for (name, setup, z, cut) in cuts.into_iter().filter(|c| c.3 != Cut::None) {
            h.execute(&world, ActivateSetup::new(&world, Some(setup)).expect("activate"));
            h.execute(&world, CreateOperation::new(&world, name, "EM-0400-2FL", SrcRef::Stock, face(z, 45.0)).expect("face"));
            if cut != Cut::NotGenerated {
                let _ = generate(&world, &mut h, name); // a refusal holds the post
            }
        }
        h.execute(&world, SetSetupWorkOffset::new(&world, "Setup3", Some(2)).expect("G56"));
        let on = SetSetupProbeWorkOffset::new(&world, Some("Setup3"), true).map(|c| h.execute(&world, c)).map_err(|e| e.to_string());

        // What stands on the machine. A part that goes to another machine keeps
        // its cuts: the height is right, or the post is held.
        let mut z = 20.0;
        if cut1 == Cut::Cuts { z = 19.5; }
        let empty = cut2 != Cut::Cuts;
        // A setup that nothing enters, with the untouched copy of the block in
        // the same hold, is no word of the user: Setup3 has the part of Setup1.
        let skipped = empty && !turn;
        let enter = |z: &mut f64, own: bool, new_hold: bool, change: bool| {
            if own && (new_hold || change) {
                *z = 20.0;
            }
        };
        if !(skipped && second && !third) {
            enter(&mut z, source2 == StockSource::Own, turn, second);
        }
        if cut2 == Cut::Cuts { z = 19.0; }
        if !(skipped && second && !third) {
            enter(&mut z, source3 == StockSource::Own, false, second != third);
        }
        let open = [cut1, cut2].contains(&Cut::NotGenerated);
        let row = format!("Setup1 {cut1:?}, Setup2 {cut2:?} turned={turn} {source2:?}, Setup3 {source3:?}");

        let mut check = |when: &str, got: Result<f64, String>| {
            rows += 1;
            match got {
                Ok(p) if open || (p - z).abs() > 1e-6 => bad.push(format!("{row}, {when}: posts {p}, {z} stands (open={open})")),
                Ok(_) => right += 1,
                Err(_) => {}
            }
        };
        let made = on.and_then(|()| generate(&world, &mut h, "ProbeWCS1"));
        for (name, .., cut) in cuts {
            if cut == Cut::Suppressed { suppress(&world, &mut h, name); }
        }
        check("cut goes out after the probe", made.and_then(|()| mounted(&world)));
        let _ = if cut2 == Cut::Cuts { generate(&world, &mut h, "Face2") } else { Ok(()) };
        let made = generate(&world, &mut h, "ProbeWCS1");
        check("probe again", made.and_then(|()| mounted(&world)));
    }
    assert_eq!(rows, 256);
    assert!(right > 40, "the table is not held as a whole: {right}");
    assert!(bad.is_empty(), "{} of {rows} rows\n{}", bad.len(), bad.join("\n"));
}

#[test]
fn each_cut_state_on_one_machine() {
    table(false, false);
}

#[test]
fn each_cut_state_with_setup2_and_setup3_on_another_machine() {
    table(true, true);
}

#[test]
fn each_cut_state_with_setup3_on_another_machine() {
    table(false, true);
}

#[test]
fn each_cut_state_with_only_setup2_on_another_machine() {
    table(true, false);
}

/// The column grid does not hold a tilted cut, so the height after one is
/// refused by name.
#[test]
fn a_tilted_cut_in_the_same_hold_is_refused_by_name() {
    let (world, mut h) = two(None, StockSource::Own);
    let mut params = face(18.0, 45.0);
    if let OpParams::Face { tilt, .. } = &mut params {
        *tilt = Some(camcraft_app::operation::Tilt { basis_version: 1, a_deg: 15.0, b_deg: 0.0, origin: [0.0, 0.0, 0.0] });
    }
    h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("Setup1"));
    h.execute(&world, CreateOperation::new(&world, "Face1", "EM-0400-2FL", SrcRef::Stock, params).expect("face"));
    generate(&world, &mut h, "Face1").expect("a tilted face");
    let why = generate(&world, &mut h, "ProbeWCS1").expect_err("no height is known");
    assert!(why.contains("posed moves are not modelled"), "{why}");
}

/// A plate 40 x 40 x 20 with a pocket 20 x 20 down to Z10, open at the top.
fn plate_with_pocket() -> camcraft_app::geometry::Mesh {
    use camcraft_app::geometry::{Mesh, Triangle, cube};
    let ring = |r: f64, z: f64| [(-r, -r), (r, -r), (r, r), (-r, r)].map(|(x, y)| Point3::new(x, y, z));
    let mut facets = cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 20.0)).facets.to_vec();
    facets.retain(|t| ![t.a, t.b, t.c].iter().all(|v| v.z == 20.0));
    let (rim, edge, floor) = (ring(20.0, 20.0), ring(10.0, 20.0), ring(10.0, 10.0));
    let mut quad = |a, b, c, d| facets.extend([Triangle::new(a, b, c), Triangle::new(a, c, d)]);
    for k in 0..4 {
        let n = (k + 1) % 4;
        quad(rim[k], rim[n], edge[n], edge[k]);
        quad(edge[k], edge[n], floor[n], floor[k]);
    }
    quad(floor[0], floor[1], floor[2], floor[3]);
    Mesh::from_facets(facets)
}

/// Setup1 clears the pocket down to Z10. In a new block of Setup2 all of it
/// stands, so the rest pocket of Setup3 cuts it again. In the same block
/// nothing is left.
#[test]
fn a_rest_pocket_cuts_the_new_block_and_not_the_cleared_one() {
    use camcraft_app::{links::Links, machining2d::PocketStrategy, machining3d::Entry3D};
    let pocket = |rest_rough| OpParams::Pocket3D {
        pass_start: Default::default(), links: Links::ROUGH3D, stepover: 4.0, stock_to_leave: 0.0,
        clearance_z: Height::fixed(45.0), retract_z: Some(Height::fixed(22.0)), top_z: Height::fixed(20.0), bottom_z: Height::fixed(10.0),
        stepdown: 5.0, feed: 1200.0, plunge_feed: 300.0, climb: true, strategy: PocketStrategy::Zigzag, entry: Entry3D::Plunge,
        helix_radius: 2.0, rest_rough, optimal_load: camcraft_app::load::DEFAULT_OPTIMAL_LOAD, feed_opt: false, shell: false,
        method: camcraft_app::machining2d::AdaptiveMethod::Spiral, picks: Default::default(),
    };
    for new_block in [true, false] {
        let (world, mut h) = two(None, StockSource::FromPrevious);
        turned_part(&world, &mut h, if new_block { StockSource::Own } else { StockSource::FromPrevious }, plate_with_pocket());
        next(&world, &mut h, "Setup2", "Setup3", Some(StockSource::FromPrevious));
        for (name, setup, rest) in [("Pocket1", "Setup1", false), ("Pocket3", "Setup3", true)] {
            h.execute(&world, ActivateSetup::new(&world, Some(setup)).expect("activate"));
            h.execute(&world, CreateOperation::new(&world, name, "EM-0400-2FL", SrcRef::Entity("part".into()), pocket(rest)).expect("pocket"));
        }
        generate(&world, &mut h, "Pocket1").expect("the first pocket");
        let made = generate(&world, &mut h, "Pocket3");
        if new_block {
            made.expect("a solid block");
            let path = model::find_by_name(&world, "Pocket3").and_then(|e| model::toolpath_of(&world, &e)).expect("a path");
            let low = path.path.moves.iter().map(|m| m.to.z).fold(f64::INFINITY, f64::min);
            assert!((low - 10.0).abs() < 1e-6, "down to {low}");
        } else {
            let why = made.expect_err("cleared by Setup1");
            assert!(why.contains("nothing left to cut"), "{why}");
        }
    }
}
