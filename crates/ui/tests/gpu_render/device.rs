//! The one graphics device that this test binary renders with.
//! Provenance: our own test helper.

use std::sync::{Arc, OnceLock};

use egui_wgpu::wgpu;

/// Software adapter first, else the hardware one (#615); no adapter at
/// all prints a loud SKIP, and `CAMCRAFT_REQUIRE_GPU=1` fails instead.
fn device_and_queue() -> Option<(wgpu::Device, wgpu::Queue)> {
    match camcraft_ui::headless_gpu::device_for_test("gpu_render") {
        Ok(gpu) => gpu.map(|g| (g.device, g.queue)),
        Err(err) => panic!("{err}"),
    }
}

/// This binary renders every frame on one fallback device. Device
/// creation and teardown are the cross-process crash point (sibling GPU
/// test binaries and egui_kittest's harness devices build their own in
/// parallel processes), so a per-frame device made this binary the
/// suite's loudest racer. One `OnceLock` creation per run, held until
/// process exit - the OS closes it, no in-process device drop races a
/// sibling's creation. Callers hold `GPU_TEST_LOCK` across use.
pub(super) fn shared_device() -> Option<(Arc<wgpu::Device>, Arc<wgpu::Queue>)> {
    static SHARED: OnceLock<Option<(Arc<wgpu::Device>, Arc<wgpu::Queue>)>> = OnceLock::new();
    SHARED
        .get_or_init(|| device_and_queue().map(|(d, q)| (Arc::new(d), Arc::new(q))))
        .clone()
}
