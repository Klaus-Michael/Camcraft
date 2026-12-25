//! #7442: the posted entry of a 2D Chamfer rapids to the retract plane.
//! Gate map: covers app::operation (chamfer_sketch, generate), app::posting.
//! Provenance: the issue's synthetic DXF square; the rapid-to-R-plane then
//! feed convention of public G-code manuals.

use super::*;

/// The posted line that moves Z last before the cut depth, and the line
/// that feeds to the depth.
fn entry_lines(program: &str) -> (String, String) {
    let z_lines: Vec<&str> = program.lines().filter(|l| l.split_whitespace().any(|w| w.starts_with('Z'))).collect();
    let cut = z_lines.iter().position(|l| l.contains("Z9.5")).expect("a feed to the cone's depth");
    assert!(cut > 0, "{program}");
    (z_lines[cut - 1].to_owned(), z_lines[cut].to_owned())
}

#[test]
fn the_posted_entry_rapids_to_the_retract_plane_and_feeds_from_there() {
    for (tag, retract, start) in [("typed", Some(12.0), 12.0), ("unset", None, 20.0)] {
        let mut params = chamfer_params();
        if let OpParams::Chamfer2D { retract_z, .. } = &mut params {
            *retract_z = retract.map(Height::fixed);
        }
        let (dir, world, mut history) = fixture(&format!("closed-chamfer-retract-{tag}"), rectangle_dxf(), params);
        let path = generate(&world, &mut history);
        let plunge = path.moves.iter().find(|m| m.kind == MoveKind::Plunge).expect("an entry");
        assert_eq!((plunge.from.z, plunge.to.z), (start, 9.5), "{tag}");
        let program = post(&world);
        let (before, cut) = entry_lines(&program);
        assert!(before.contains(&format!("Z{start:.0}.")) && !before.contains('F'), "{tag}: {before}\n{program}");
        assert!(cut.contains('F'), "{tag}: the cut entry is a feed: {cut}");
        std::fs::remove_dir_all(dir).expect("remove fixture");
    }
}
