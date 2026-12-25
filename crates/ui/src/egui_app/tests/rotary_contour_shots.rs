//! #7175 slice 2 screenshot capture (run by hand, `#[ignore]`): a
//! project named by `CAMCRAFT_7175C_PROJECT` opened in the shell, its
//! Rotary Contour op ("Rotary contour") generated and selected, and the
//! viewport rendered through the guide rig (`guide_images`) to
//! `CAMCRAFT_7175C_SHOTS_OUT/<tag>-<view>.png`, the tag from
//! `CAMCRAFT_7175C_SHOTS_TAG` (default "after"). Run on the parent head
//! for "before" (the file copied there) and here for "after".
//! Provenance: our own capture rig (`machine_view_shots`' pattern); no
//! vendor material consulted.

use super::*;

use crate::viewport::Camera;

#[ignore = "screenshot capture for #7175, run by hand with CAMCRAFT_7175C_PROJECT and CAMCRAFT_7175C_SHOTS_OUT set"]
#[test]
fn render_rotary_contour_evidence_7175() {
    let (Some(project), Some(out)) = (std::env::var_os("CAMCRAFT_7175C_PROJECT"), std::env::var_os("CAMCRAFT_7175C_SHOTS_OUT")) else {
        return;
    };
    let out = std::path::PathBuf::from(out);
    let tag = std::env::var("CAMCRAFT_7175C_SHOTS_TAG").unwrap_or_else(|_| "after".into());
    std::fs::create_dir_all(&out).expect("the folder");
    let mut h = shell_harness();
    h.run();
    h.state_mut().state.pending.push_back(CommandKind::OpenProjectFile(project.into()));
    h.run();
    {
        let st = &mut h.state_mut().state;
        st.pending.push_back(CommandKind::GenerateOperation("Rotary contour".into()));
        st.settle();
        st.pending.push_back(CommandKind::Select(Some("Rotary contour".into())));
        st.drain_actions();
        crate::actions::frame_all(st);
    }
    let framed = h.state().state.cam;
    let oblique = Camera::frame([47.0, 0.0, 0.0], 55.0).toward([0.55, -1.0, 0.6]);
    for (view, cam) in [("framed", framed), ("oblique", oblique)] {
        h.state_mut().state.cam = cam;
        let png = super::guide_images::paint_and_capture(&mut h);
        std::fs::write(out.join(format!("{tag}-{view}.png")), png).expect("the PNG is written");
    }
}
