//! #5623: the 3D Finish page's Holder tilt row: Off keeps the tool on the
//! setup's axis (`None`, what every older file says), and clearing Off
//! states a lean the motion law accepts.
//! With `CAMCRAFT_5623_EVIDENCE_DIR` set, the page is also rendered to
//! PNG for the PR's screenshots (never snapshot goldens).
//! Provenance: our own regression pin over the mill3d page's draft
//! params; the seeded demo document; no vendor material consulted.

use super::*;

/// A real page render for PR evidence, only when asked for.
fn evidence(h: &mut Harness<'static, ShellUi>, name: &str) {
    if let Some(dir) = std::env::var_os("CAMCRAFT_5623_EVIDENCE_DIR") {
        let _gpu = crate::headless_gpu::gpu_guard();
        let path = std::path::PathBuf::from(dir).join(format!("{name}.png"));
        h.render().expect("render 3D Finish page").save(path).expect("save 3D Finish evidence");
    }
}

fn stated(h: &Harness<'static, ShellUi>) -> Option<f64> {
    let OpParams::Finish3D { holder_tilt, .. } = &h.state().state.op_ui.params else {
        panic!("a 3D Finish draft");
    };
    *holder_tilt
}

#[test]
fn the_holder_tilt_row_is_off_until_a_lean_is_stated() {
    let mut h = shell_harness();
    rack(&mut h.state_mut().state, &["BN-0600"]);
    crate::actions::add_operation(&mut h.state_mut().state, camcraft_app::operation::OpType::Finish3D as usize);
    h.state_mut().state.op_tab = 2; // Passes - the row's own tab
    h.run_steps(2);
    assert_eq!(stated(&h), None, "a new 3D Finish keeps the tool upright");
    // The row sits low on the page: bring it into view before the click.
    h.get_by_label("Holder tilt").scroll_to_me();
    h.run_steps(4);
    let row = h.get_by_label("Holder tilt").rect();
    evidence(&mut h, "5623-holder-tilt-off");
    // The row's own Off toggle: the one on the row's line.
    let off = h
        .query_all_by_label("Off")
        .find(|n| (n.rect().center().y - row.center().y).abs() < row.height())
        .expect("the row's Off toggle");
    // Chord tolerance's long Auto text widens the page under it and cuts
    // the rows there off at the right: this row stands above it, in one
    // column with the Off toggle of Fill openings.
    let fill = h.get_by_label("Fill openings").rect();
    let fill_off = h
        .query_all_by_label("Off")
        .find(|n| (n.rect().center().y - fill.center().y).abs() < fill.height())
        .expect("Fill openings' Off toggle");
    let (x, column) = (off.rect().min.x, fill_off.rect().min.x);
    assert!((x - column).abs() < 1.0, "the toggle stands at x {x}, its column at {column}");
    off.click();
    h.run_steps(2);
    let lean = stated(&h).expect("clearing Off states a lean");
    assert_eq!(camcraft_app::multiaxis::holder_tilt_refusal(Some(lean)), None, "the seeded lean of {lean} deg is one the law takes");
    h.run_steps(4); // the row's new field settles in its column
    evidence(&mut h, "5623-holder-tilt-stated");
}
