//! #6868 screenshot capture (run by hand, `#[ignore]`): the seeded block
//! with the shipped Doosan DNM 5700 mounted, rendered through the guide
//! rig (`guide_images::paint_and_capture`) with the Show machine box off,
//! on at rest, and on at one playback frame. The PNGs go to the folder
//! `CAMCRAFT_6868_SHOTS_OUT`.
//! Provenance: our own capture rig (`guide_images.rs`'s pattern); no
//! vendor material consulted.

use super::*;
use camcraft_app::{machine, posting};

use crate::state::Sim;
use crate::viewport::Camera;

#[ignore = "screenshot capture for #6868, run by hand with CAMCRAFT_6868_SHOTS_OUT set"]
#[test]
fn render_show_machine_evidence_6868() {
    let out = std::env::var_os("CAMCRAFT_6868_SHOTS_OUT").map(std::path::PathBuf::from).expect("CAMCRAFT_6868_SHOTS_OUT names the folder");
    std::fs::create_dir_all(&out).expect("the folder");
    let mut h = shell_harness();
    h.run();
    {
        let st = &mut h.state_mut().state;
        let name = "Doosan DNM 5700";
        let m = machine::parse_mch(posting::builtin_machine_text(name).expect("reads")).expect("parses");
        camcraft_app::testkit::machine(&st.world, &posting::builtin_path(name), Some(&m));
        st.show_work_envelope = true;
    }
    let far = Camera::frame([0.0, 0.0, 150.0], 1500.0).toward([0.9, -1.3, 0.55]);
    let near = Camera::frame([30.0, 30.0, 120.0], 260.0).toward([0.9, -1.3, 0.35]);
    let shot = |h: &mut Harness<'static, ShellUi>, file: &str, on: bool, cam: Camera, sim: Option<f64>| {
        let st = &mut h.state_mut().state;
        st.show_machine = on;
        st.cam = cam;
        st.sim = sim.map(|t| Sim { t, playing: false, speed: 1.0 });
        if sim.is_some() {
            crate::egui_app::shell::cached_script(st);
        }
        let png = super::guide_images::paint_and_capture(h);
        std::fs::write(out.join(file), png).expect("the PNG is written");
    };
    shot(&mut h, "before-box-off.png", false, far, None);
    shot(&mut h, "after-rest.png", true, far, None);
    shot(&mut h, "after-playback-far.png", true, far, Some(6.0));
    shot(&mut h, "after-playback-near.png", true, near, Some(6.0));
}
