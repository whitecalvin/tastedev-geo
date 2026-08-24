# ADR 0474: Reference differential contract closure

## Context

The current source passed the seven official OGC CITE suites at revision `8eacea7`, but a fresh
reference differential replay exposed narrower GeoServer compatibility differences. WFS schema
locations, GML coordinate precision, result-page links and malformed CQL exceptions differed.
WMS blank exceptions and ColorMap legends differed in alpha or layout. WMTS and WCS boundary
exceptions used different locator spelling or stable message categories.

## Decision

- Publish versioned local GML schema routes and use them from `DescribeFeatureType`.
- Preserve eight decimal GML ordinates, WFS 1.0 attribute cardinality/nullability, and emit WFS 2.0
  result links only for hits or an explicitly requested `startIndex` page.
- Map malformed CQL to the non-disclosing reference `NoApplicableCode`/other-category contract.
- Keep blank exception pixels opaque and render ColorMap legends as bounded GeoServer-compatible
  entry and interpolation bands, rechecking the expanded output dimensions against image limits.
- Preserve reference WMTS/WCS exception codes while matching their operation-specific locator
  spelling and non-disclosing stable message category.

## Verification

The unchanged semantic and visual thresholds pass all 17 live differential cases. The run covers
WFS/WMS/WMTS/WCS success, errors, authorization and resource boundaries, including reference and
candidate PostGIS lock-wait cancellation plus follow-up recovery. ColorMap comparison reports SSIM
`0.9999962357405578` and mean absolute error `0.07735697018533441`. Workspace formatting, all-target
all-feature Clippy with warnings denied, unit tests and documentation tests pass.

## Consequences

This closes the current live differential regression set without waivers or comparator relaxation.
The diagnostic binary and captures are untracked and unsigned. A clean committed rebuild and exact
source/binary/environment binding remain required before component evidence can be release-eligible;
hosted OCI, signatures, distributed production evidence, operator-manual endurance and final
acceptance remain HOLD.
