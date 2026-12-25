#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let _ = camcraft_geometry::svg::parse_with_limits(
        data,
        None,
        camcraft_geometry::drawing::ImportLimits::default(),
    );
});
