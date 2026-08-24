# ADR 0454: WFS 1.0 legacy wire contract and CITE fixture boundary

## Status

Accepted, with official fixture-backed conformance on HOLD.

## Context

The official WFS 1.0 TEAM Engine suite passed all eight GetCapabilities assertions but exposed three implementation gaps independent of feature data: service errors used the newer OWS exception envelope, DescribeFeatureType accepted unsupported output formats, and GetFeature rejected the legacy unknown-output-format fallback expected by the pinned suite. The remaining suite requests address the standard `cdf` and `cgf` feature collections, which are not present in the configured deployment data directory.

## Decision

- WFS 1.0 errors use a namespace-qualified `ogc:ServiceExceptionReport` bound to the WFS 1.0 OGC exception schema and the legacy service-exception media type.
- WFS 1.0 DescribeFeatureType accepts an omitted output format or `XMLSCHEMA`; unsupported formats fail before schema serialization.
- WFS 1.0 GetFeature maps an unknown output-format token to the bounded GML profile required by the pinned official suite. WFS 1.1 and 2.0 continue to reject unknown formats.
- Protocol code does not synthesize the CITE `cdf` or `cgf` feature types. Fixture-backed schema, cardinality and filter assertions remain HOLD until those exact datasets are deployed read-only.

## Evidence

Focused ogc-common, WFS and server tests plus all-target/all-feature Clippy pass. Official release-profile WFS 1.0 run r4 improves from 11 to 14 aggregate passes: GetCapabilities remains 8/8 and the three legacy DescribeFeatureType error assertions now pass. The remaining five DescribeFeatureType and 125 GetFeature/filter leaf failures reference absent `cdf`/`cgf` types, so the WFS 1.0 release gate remains HOLD.
