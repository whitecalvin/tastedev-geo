#![no_main]
#![forbid(unsafe_code)]

use filter::FilterLimits;
use libfuzzer_sys::fuzz_target;
use style::ParseLimits;

fuzz_target!(|data: &[u8]| {
    const MAX_INPUT_BYTES: usize = 64 * 1024;
    if data.len() > MAX_INPUT_BYTES {
        return;
    }
    let filter_limits = FilterLimits {
        max_input_bytes: MAX_INPUT_BYTES,
        max_tokens: 4096,
        max_nodes: 1024,
        max_depth: 32,
        max_literal_bytes: 8192,
        max_in_values: 256,
    };
    let _ = filter::parse_filter_xml(data, filter_limits);
    let _ = ogc_common::KvpParameters::parse(data);
    let _ = ogc_common::RequestContext::from_query("fuzz".to_owned(), data);
    let _ = wfs::request_context_from_xml("fuzz".to_owned(), data, MAX_INPUT_BYTES);
    let _ = wcs::request_context_from_xml("fuzz".to_owned(), data, MAX_INPUT_BYTES);
    if let Ok(text) = std::str::from_utf8(data) {
        let _ = filter::parse_cql(text, filter_limits);
    }
    let style_limits = ParseLimits {
        max_document_bytes: MAX_INPUT_BYTES,
        max_depth: 32,
        max_elements: 4096,
        max_text_bytes: 8192,
    };
    let _ = style::parse_sld(data, style_limits);
});
