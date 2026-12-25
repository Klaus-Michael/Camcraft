//! #7024: the text of each kind of holder on a tool list row, built from
//! the bodies that the app itself lands.
//! Provenance: our own tests over shipped tools and holders.

use super::*;
use camcraft_app::geometry::{Point3, Triangle};
use camcraft_app::holder_library::HolderRef;
use camcraft_app::tool_body::{build, build_library, build_spun};
use camcraft_app::tool_body_lathe;
use camcraft_app::lathe_holder::LathePlacement;
use camcraft_app::spun::{SpunPoint, SpunProfile};

const MM: Unit = Unit::Millimeters;

fn tool(kind: ToolKind) -> Tool {
    match camcraft_app::tools::catalog().into_iter().find(|(_, t)| t.kind == kind) {
        Some((_, t)) => t,
        None => panic!("the catalog has a {kind}"),
    }
}

fn drawn() -> ToolBody {
    let points = [(60.0, 0.0), (60.0, 15.0), (95.0, 22.0), (95.0, 0.0)].map(|(z, r)| SpunPoint::line(z, r)).to_vec();
    build_spun(SpunProfile::new(points).unwrap_or_else(|e| panic!("{e}")))
}

fn linked() -> ToolBody {
    let Ok(e) = camcraft_app::holder_library::find("BT40 ER32") else { panic!("BT40 ER32") };
    build_library(&HolderRef::to(&e, 70.0, 45.0)).unwrap_or_else(|e| panic!("{e}"))
}

/// A closed box from `lo` to `hi`.
fn block(lo: [f64; 3], hi: [f64; 3]) -> Vec<Triangle> {
    let p = |i: usize| {
        let at = |k: usize| if (i >> k) & 1 == 1 { hi[k] } else { lo[k] };
        Point3::new(at(0), at(1), at(2))
    };
    let quads = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
    quads.iter().flat_map(|q| [Triangle::new(p(q[0]), p(q[1]), p(q[2])), Triangle::new(p(q[0]), p(q[2]), p(q[3]))]).collect()
}

fn mesh() -> ToolBody {
    build("vendor.stl", [0.0, 0.0, 1.0], 0.0, block([-10.0, -10.0, 60.0], [10.0, 10.0, 90.0])).unwrap_or_else(|e| panic!("{e}"))
}

fn lathe() -> ToolBody {
    let place = LathePlacement { radial: [1.0, 0.0, 0.0], along: [0.0, 0.0, 1.0], tip: [0.0; 3] };
    tool_body_lathe::build("bar.stl", place, None, block([1.0, -5.0, 1.0], [40.0, 5.0, 20.0])).unwrap_or_else(|e| panic!("{e}"))
}

fn row(body: Option<ToolBody>, t: &Tool) -> [String; 4] {
    let h = read(body);
    let h = h.as_ref();
    [cell(h, MM), gauge(h, MM), cell_hint(h, t, MM), gauge_hint(h).to_owned()]
}

#[test]
fn each_kind_of_holder_has_its_own_cell_and_gauge() {
    let t = tool(ToolKind::EndMill);
    let mut stack = drawn();
    stack.source = ASSEMBLY_SOURCE.to_owned();
    // A profile read from a DXF keeps its file's name as the source.
    let mut dxf = drawn();
    dxf.source = "profile (chuck.dxf)".into();
    for (body, holder, g) in [
        (None, "No holder", "-"),
        (Some(linked()), "BT40 ER32 x 115", "115"),
        (Some(drawn()), "Drawn", "Unknown"),
        (Some(dxf), "Drawn", "Unknown"),
        (Some(stack), "Assembly", "-"),
        (Some(mesh()), "Body vendor.stl", "Unknown"),
        (Some(lathe()), "Body bar.stl", "-"),
    ] {
        let r = row(body, &t);
        assert_eq!((r[0].as_str(), r[1].as_str()), (holder, g), "{r:?}");
    }
}

#[test]
fn a_tool_without_a_holder_names_the_cylinder_that_the_checks_read() {
    let mut t = tool(ToolKind::EndMill);
    (t.holder_d, t.holder_len) = (32.0, 25.0);
    assert!(row(None, &t)[2].contains("the holder cylinder from the tool's dimensions, Ø32 x 25 mm"), "{:?}", row(None, &t));
    for (d, len) in [(0.0, 25.0), (32.0, 0.0), (f64::NAN, 25.0)] {
        (t.holder_d, t.holder_len) = (d, len);
        let hint = row(None, &t)[2].clone();
        assert!(hint.contains("have no holder to check") && !hint.contains("cylinder"), "{d} x {len}: {hint}");
    }
    let hint = row(None, &tool(ToolKind::Turning))[2].clone();
    assert!(hint.contains("only the cutting edge") && !hint.contains("collision checks"), "a turning tool: {hint}");
}

#[test]
fn the_machine_default_and_a_boring_bar_say_their_own_rule() {
    let mut body = linked();
    body.machine_default = true;
    let hint = row(Some(body), &tool(ToolKind::EndMill))[2].clone();
    assert!(hint.contains("machine's default holder") && hint.contains("never less than the holder cylinder"), "{hint}");
    let bore = tool(ToolKind::Bore);
    assert!(row(Some(drawn()), &bore)[2].contains("a turning operation does not check it"));
    assert!(row(Some(lathe()), &bore)[2].contains("on a mill, the collision checks have no holder to check"));
    assert!(row(None, &bore)[2].contains("a turning operation checks only the cutting edge"));
}
