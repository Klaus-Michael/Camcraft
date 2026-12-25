//! #4327: the ISO30 holders of the holder library as built-in
//! components. ISO30 is the router spindles' name of DIN 69871 size 30
//! (ISO 7388-1); its code mates only ISO30. Pinned: each ISO30 entry is
//! a built-in adaptive item on that code, its geometry is the library
//! outline at the library gauge length, and the library entry itself
//! (what a saved project's holder name resolves to) is unchanged.
//! SF32 uses the same component and mating checks on its own connection.
//! Provenance: our own tests over our own holder table.

use camcraft_app::component_library as lib;
use camcraft_tools::component::{ADAPTIVE_PORT, ComponentKind};
use camcraft_tools::component_geometry::ComponentGeometry;
use camcraft_tools::connection_code::ConnectionCode;
use camcraft_tools::holder_library;

#[test]
fn every_iso30_holder_is_a_built_in_with_its_library_geometry() {
    check_builtins("ISO30");
}

#[test]
fn sf32_mates_only_its_own_mount_and_keeps_its_library_geometry() {
    check_builtins("SF32");
    let sf = ConnectionCode::parse("sf 32").unwrap();
    assert_eq!(sf.to_string(), "SF32");
    assert!(sf.takes(&sf));
    for other in ["BT30", "SK30", "ISO30"] {
        let mount = ConnectionCode::parse(other).unwrap();
        assert!(!sf.takes(&mount) && !mount.takes(&sf));
    }
}

fn check_builtins(name: &str) {
    let all = lib::builtins();
    let code = ConnectionCode::parse(name).expect("mount code");
    let mut n = 0;
    for e in holder_library::library() {
        let Some(taper) = e.taper else { continue };
        if taper.name != name {
            continue;
        }
        let id = format!("builtin:holder:{}", e.name());
        let c = all.iter().find(|c| c.component.id() == id).unwrap_or_else(|| panic!("'{id}' is not a built-in"));
        let ComponentKind::AdaptiveItem { mcs, .. } = c.component.kind() else { panic!("'{id}' is not an adaptive item") };
        assert_eq!(*mcs, code, "{id}");
        let want = ComponentGeometry::holder(&e, ADAPTIVE_PORT, e.gauge_len).expect("library geometry");
        assert_eq!(c.geometry, want, "{id}: geometry is the library outline");
        // The entry that a saved project names still resolves, unchanged.
        let again = holder_library::find(&e.name()).expect("entry resolves by name");
        assert_eq!(again.gauge_len, e.gauge_len, "{id}");
        n += 1;
    }
    assert!(n >= 1, "the library has {name} holders ({n})");
}

#[test]
fn an_iso30_holder_does_not_mate_an_sk30_machine_side() {
    let iso = ConnectionCode::parse("ISO30").expect("ISO30");
    let sk = ConnectionCode::parse("SK30").expect("SK30");
    assert!(!sk.takes(&iso) && !iso.takes(&sk));
}
