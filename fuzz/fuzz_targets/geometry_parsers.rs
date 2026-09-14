#![no_main]
#![forbid(unsafe_code)]

use tastegeo_geometry::GeometryLimits;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let limits = GeometryLimits {
        max_input_bytes: 64 * 1024,
        max_coordinates: 4096,
        max_collection_depth: 32,
    };
    let _ = tastegeo_geometry::from_wkb(data, limits);
    let _ = tastegeo_geometry::from_geojson(data, limits);
    if let Ok(text) = std::str::from_utf8(data) {
        let _ = tastegeo_geometry::from_wkt(text, limits);
    }
});
