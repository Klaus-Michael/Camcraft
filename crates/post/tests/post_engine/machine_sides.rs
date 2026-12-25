//! #4124: the moving side of each axis of each shipped `.mch` file. A
//! file that states its `head` beside the axes reads every axis as moving
//! the table; the files whose physical structure a source states are
//! nested as the machine moves, and each one is pinned here. A file whose
//! structure no source states stays as it was and is named in `OPEN`
//! with the reason, so a later fix must take it off that list.
//! Provenance: our own test over our own machine files; the structure of
//! each machine is recorded in `docs/decisions/4124-mch-part-nesting.md`
//! (the maker's public documentation, or the machine class of the
//! machine-tool handbooks: a C-frame mill, a moving-gantry router).
//!
//! Gate map (M4.4): covers camcraft_post::machine (tree).

use camcraft_post::machine::{parse_mch_tree, MachineTree, MovingSide, PartKind};

fn machines_dir() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/machines")
}

fn shipped(name: &str) -> MachineTree {
    let text = std::fs::read_to_string(machines_dir().join(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
    parse_mch_tree(&text).unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// The axis letters that move `side`, in the order of the tree.
fn letters(t: &MachineTree, side: MovingSide) -> String {
    let on: Vec<&str> = t.parts.iter().filter(|p| p.moving_side == Some(side)).map(|p| p.name.as_str()).collect();
    on.join(" ")
}

/// The axis letters from the root down to the first part of `kind`.
fn letters_down_to(t: &MachineTree, kind: PartKind, name: &str) -> String {
    let i = t.parts.iter().position(|p| p.kind == kind && (kind == PartKind::Head || p.name == name));
    let chain = t.chain(i.unwrap_or_else(|| panic!("no {name} part")));
    let on: Vec<&str> = chain.iter().filter(|p| p.moving_side.is_some()).map(|p| p.name.as_str()).collect();
    on.join(" ")
}

/// Each shipped file that states a part tree and a known structure: the
/// letters that move the tool, then the letters that move the table.
const SIDES: &[(&str, &str, &str)] = &[
    ("ac-trunnion-mach4.mch", "Z", "A C X Y"),
    ("agiecut-classic-2s.mch", "Z U V", "X Y"),
    ("carbide3d-shapeoko-5-pro-2x2.mch", "Y X Z", ""),
    ("carbide3d-shapeoko-5-pro-4x2.mch", "Y X Z", ""),
    ("carbide3d-shapeoko-5-pro-4x4.mch", "Y X Z", ""),
    ("doosan-dnm-3axis.mch", "Z", "X Y"),
    ("doosan-dnm.mch", "Z", "X Y A"),
    ("emco-vmc-200.mch", "Z", "X Y"),
    ("fehlmann-picomax55.mch", "Z", "X Y"),
    ("grbl-laser.mch", "Y X", ""),
    ("grblhal-4axis.mch", "Z", "A X Y"),
    ("haas-dm1.mch", "Z", "Y X"),
    ("haas-dt1.mch", "Z", "Y X"),
    ("haas-mini-mill.mch", "Z", "Y X"),
    ("haas-vf2-hrt210.mch", "Z", "Y X A"),
    ("haas-vf2.mch", "Z", "Y X"),
    ("haas-vf2ss.mch", "Z", "Y X"),
    ("haas-vf2ssyt.mch", "Z", "Y X"),
    ("haas-vf7-classic.mch", "Z", "Y X"),
    ("inventables-x-carve-1000.mch", "Y X Z", ""),
    ("inventables-x-carve-pro-4x2.mch", "Y X Z", ""),
    ("inventables-x-carve-pro-4x4.mch", "Y X Z", ""),
    // Pins today's reading: C carries the work spindle, a reader fault (see the decision file).
    ("millturn.mch", "C", "X Y Z"),
    ("ooznest-workbee-1000x1500.mch", "Y X Z", ""),
    ("sienci-altmill-2x4.mch", "Y X Z", ""),
    ("sienci-altmill-4x4.mch", "Y X Z", ""),
    ("sienci-altmill-4x8.mch", "Y X Z", ""),
    ("sinker-edm.mch", "Z", "X Y"),
    ("tilthead.mch", "Z A B", "X Y"),
    ("tormach-1100m-plus.mch", "Z", "Y X"),
    ("tormach-1100m.mch", "Z", "Y X"),
    ("tormach-1100mx.mch", "Z", "Y X"),
    ("tormach-1300pl.mch", "Y X Z", ""),
    ("tormach-1500mx.mch", "Z", "Y X"),
    ("tormach-24r.mch", "Y X Z", ""),
    ("tormach-770m-plus.mch", "Z", "Y X"),
    ("tormach-770m.mch", "Z", "Y X"),
    ("tormach-770mx-microarc4-right.mch", "Z", "Y X A"),
    ("tormach-770mx-microarc4.mch", "Z", "Y X A"),
    ("tormach-770mx-ml.mch", "Z", "Y X"),
    ("tormach-770mx.mch", "Z", "Y X"),
    ("tormach-pcnc1100-s1.mch", "Z", "Y X"),
    ("tormach-pcnc1100-s2.mch", "Z", "Y X"),
    ("tormach-pcnc1100-s3.mch", "Z", "Y X"),
    ("tormach-pcnc440.mch", "Z", "Y X"),
    ("tormach-pcnc770-s3.mch", "Z", "Y X"),
    ("tormach-pcnc770.mch", "Z", "Y X"),
    ("tormach-xstech.mch", "X Z", "Y"),
    ("vmc.mch", "Z", "Y X"),
];

/// Each shipped file that still states its `head` beside the axes, and
/// why: its sides are not the physical ones.
const OPEN: &[(&str, &str)] = &[
    ("fluidnc-3040.mch", "a generic class: 3040 routers are built with a moving gantry and with a moving table"),
    ("fluidnc-4axis.mch", "a controller profile: it names no machine"),
    ("g-edm.mch", "a template: each build is different"),
    ("grbl-3axis.mch", "a controller profile: it names no machine"),
    ("grbl-4axis.mch", "a controller profile: it names no machine"),
    ("grblhal-3axis.mch", "a controller profile: it names no machine"),
    ("linuxcnc-3axis.mch", "a controller profile: it names no machine"),
    ("linuxcnc-4axis.mch", "a controller profile: it names no machine"),
    ("tinyg-3axis.mch", "a controller profile: it names no machine"),
    ("makera-carvera-air.mch", "no maker document states which member moves in Y"),
    ("makera-carvera.mch", "no maker document states which member moves in Y"),
    ("makera-z1-pro.mch", "no maker document states which member moves in Y"),
    ("makera-z1.mch", "no maker document states which member moves in Y"),
    ("maxicam-s0609.mch", "no document of this model was found"),
    ("mikron-wf3-dcm-linuxcnc.mch", "the sources do not state which of the table and the ram is X and which is Y"),
    ("sainsmart-genmitsu-3030-prover-ultra.mch", "stated for a sibling model only"),
    ("brother-hs70a.mch", "the HS-70A, HS-300 and HS-50A manuals do not state which member moves in X, Y, U and V (#7518)"),
    ("sodick-alc400g.mch", "no maker document states whether X and Y move the table or the column"),
    ("sodick-aq600l.mch", "no maker document states whether X and Y move the table or the column"),
    ("tormach-xstech-pro.mch", "the maker's parts diagram is of the xsTECH; none was found for the Pro"),
    ("horizontal-ab-5axis-g550style.mch", "#7522: the game's player did not state which member moves in X, Y and Z"),
    // On a lathe the `head` part is the work spindle: the slides move the
    // tool and no nesting under that head can say so.
    ("lathe.mch", "the head of a lathe file is the work spindle"),
    ("tormach-15l-slant-pro.mch", "the head of a lathe file is the work spindle"),
    ("tormach-15lx-slant-pro.mch", "the head of a lathe file is the work spindle"),
    ("tormach-8l.mch", "the head of a lathe file is the work spindle"),
];

#[test]
fn each_shipped_machine_file_states_its_moving_sides() {
    let mut seen = 0;
    for entry in std::fs::read_dir(machines_dir()).expect("assets/machines") {
        let path = entry.expect("dir entry").path();
        if path.extension().and_then(|e| e.to_str()) != Some("mch") {
            continue;
        }
        let name = path.file_name().and_then(|n| n.to_str()).expect("file name").to_owned();
        let t = shipped(&name);
        if t.parts.is_empty() {
            continue; // the mirror form states no part tree
        }
        seen += 1;
        let (tool, table) = (letters(&t, MovingSide::Tool), letters(&t, MovingSide::Table));
        let known = SIDES.iter().find(|(n, _, _)| *n == name);
        let open = OPEN.iter().find(|(n, _)| *n == name);
        match (known, open) {
            (Some((_, want_tool, want_table)), None) => {
                assert_eq!((tool.as_str(), table.as_str()), (*want_tool, *want_table), "{name}: tool side, table side");
                assert!(!tool.is_empty(), "{name}: a known machine has an axis that carries its head");
            }
            (None, Some((_, why))) => {
                assert_eq!(tool, "", "{name} is listed as open ({why}): once it is nested, move it to SIDES");
            }
            _ => panic!("{name}: list it in exactly one of SIDES and OPEN (#4124)"),
        }
    }
    assert_eq!(seen, SIDES.len() + OPEN.len(), "a listed file is not shipped");
}

#[test]
fn a_c_frame_mill_moves_the_table_in_x_and_y_and_the_head_in_z() {
    for name in ["vmc.mch", "haas-vf2.mch", "haas-mini-mill.mch", "tormach-1100mx.mch", "tormach-pcnc440.mch", "tormach-1500mx.mch"] {
        let t = shipped(name);
        // The table rides X on the Y saddle; the head rides Z on the column.
        assert_eq!(letters_down_to(&t, PartKind::Linear, "X"), "Y X", "{name}");
        assert_eq!(letters_down_to(&t, PartKind::Head, "head"), "Z", "{name}");
        for p in t.parts.iter().filter(|p| p.kind == PartKind::Linear) {
            let want = if p.name == "Z" { MovingSide::Tool } else { MovingSide::Table };
            assert_eq!(p.moving_side, Some(want), "{name}: {}", p.name);
        }
    }
}

#[test]
fn a_fourth_axis_on_the_table_rides_the_table_slides() {
    for name in ["haas-vf2-hrt210.mch", "tormach-770mx-microarc4.mch", "tormach-770mx-microarc4-right.mch"] {
        let t = shipped(name);
        assert_eq!(letters_down_to(&t, PartKind::Rotary, "A"), "Y X A", "{name}");
        let a = t.parts.iter().find(|p| p.kind == PartKind::Rotary).expect("A");
        assert_eq!(a.moving_side, Some(MovingSide::Table), "{name}: the 4th axis turns the work");
        assert_eq!(letters(&t, MovingSide::Tool), "Z", "{name}");
    }
}

#[test]
fn a_moving_gantry_machine_moves_the_tool_on_each_axis() {
    let routers = ["carbide3d-shapeoko-5-pro-4x4.mch", "inventables-x-carve-1000.mch", "sienci-altmill-4x8.mch", "ooznest-workbee-1000x1500.mch", "tormach-24r.mch", "tormach-1300pl.mch"];
    for name in routers {
        let t = shipped(name);
        // The gantry rides Y, the carriage rides X on it, the head rides Z.
        assert_eq!(letters_down_to(&t, PartKind::Head, "head"), "Y X Z", "{name}");
        assert_eq!(letters(&t, MovingSide::Table), "", "{name}: the table stands still");
    }
    let laser = shipped("grbl-laser.mch");
    assert_eq!(letters_down_to(&laser, PartKind::Head, "head"), "Y X");
    assert_eq!(letters(&laser, MovingSide::Table), "");
}

#[test]
fn a_fixed_gantry_router_moves_the_table_in_y() {
    let t = shipped("tormach-xstech.mch");
    assert_eq!(letters_down_to(&t, PartKind::Head, "head"), "X Z");
    assert_eq!(letters_down_to(&t, PartKind::Linear, "Y"), "Y", "the table slide is on the base");
    assert_eq!((letters(&t, MovingSide::Tool).as_str(), letters(&t, MovingSide::Table).as_str()), ("X Z", "Y"));
}

#[test]
fn a_wire_edm_moves_the_upper_guide_in_u_and_v() {
    // The one shipped wire EDM with a stated structure: the table rides
    // X and Y; Z carries the U-V cross slide of the upper guide.
    let t = shipped("agiecut-classic-2s.mch");
    assert_eq!(letters_down_to(&t, PartKind::Head, "head"), "Z U V");
    assert_eq!(letters(&t, MovingSide::Table), "X Y");
    // The two Sodick files and the G-EDM template are open: no source
    // states what X and Y move, so no axis of them is nested.
    for name in ["sodick-alc400g.mch", "sodick-aq600l.mch", "g-edm.mch"] {
        assert!(OPEN.iter().any(|(n, _)| *n == name), "{name}");
        assert_eq!(letters(&shipped(name), MovingSide::Tool), "", "{name}");
    }
}

#[test]
fn a_lathe_file_keeps_its_work_spindle_beside_the_slides() {
    // The `head` of a lathe file is the work spindle (`Machine.spindles`
    // counts it): the headstock is fixed to the bed, so it is under no
    // slide, and the reader's rule then names no slide as moving the
    // tool. The four files are open until the reader knows a lathe.
    for name in ["lathe.mch", "tormach-8l.mch", "tormach-15l-slant-pro.mch", "tormach-15lx-slant-pro.mch"] {
        let t = shipped(name);
        let head = t.head().expect("the work spindle");
        let parent = head.parent.and_then(|i| t.parts.get(i)).expect("the bed");
        assert_eq!(parent.kind, PartKind::Table, "{name}: the headstock is on the bed");
        assert_eq!(letters(&t, MovingSide::Table), "X Z", "{name}");
        assert!(OPEN.iter().any(|(n, _)| *n == name), "{name}");
    }
}
