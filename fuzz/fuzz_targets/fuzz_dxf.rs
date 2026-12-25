#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let _ = camcraft_geometry::dxf::parse_with_limits(
        data,
        camcraft_geometry::drawing::ImportLimits::default(),
    );
});
