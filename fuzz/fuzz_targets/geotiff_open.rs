#![no_main]
#![forbid(unsafe_code)]

use std::io::Write;

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    const MAX_BYTES: usize = 1024 * 1024;
    if data.len() > MAX_BYTES {
        return;
    }
    let Ok(mut file) = tempfile::NamedTempFile::new() else {
        return;
    };
    if file.write_all(data).is_err() || file.flush().is_err() {
        return;
    }
    let _ = tastegeo_store_geotiff::GeoTiffStore::open(file.path(), "fuzz", MAX_BYTES);
});
