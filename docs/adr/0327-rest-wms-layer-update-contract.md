# ADR 0327: Cascaded WMS layer update contract

## Status

Accepted for the native-metadata update profile.

## Context

The source WMS layer controller updates an existing cascaded resource while preserving its path
identity and store/workspace ownership. The Rust catalog represents the native layer name and CRS,
but not every GeoServer `WMSLayerInfo` field. An update contract must therefore mutate only
represented state and reject unsupported semantics explicitly.

## Decision

- Support bounded strict JSON and safe XML PUT documents on workspace-wide and store-scoped WMS
  layer item routes.
- Preserve the path name, workspace, and external WMS store identity. A conflicting document name,
  namespace, or store fails before catalog publication.
- Allow non-empty native-name changes and canonical supported CRS changes in one validated,
  persist-before-publish catalog snapshot.
- Persist omitted, true, and false `enabled` state according to ADR 0330 while retaining configured
  catalog structure and excluding disabled resources from runtime assembly.
- Return not implemented for the source `calculate` option until native and geographic bounds are
  represented and can be recomputed truthfully.
- Reject unknown JSON/XML fields, DTD/entity input, invalid Boolean values, invalid CRS identifiers,
  media mismatches, and oversized documents without mutation.
- Require the default-deny workspace `wmslayers` write grant and shared catalog mutation gate.

## Verification

Contract tests cover strict JSON, safe nested XML references, unknown fields, DTD rejection, and
Boolean parsing. Authenticated HTTP regressions update native name and CRS, persist enabled state,
transfer that state across a native-name update, and prove calculate requests leave the generation
unchanged. Related formatting and all-target/all-feature Clippy checks pass with warnings denied.

## Consequences

Represented cascaded layer metadata and enabled state can be updated atomically without claiming
unsupported GeoServer fields. Bounds calculation, full metadata, HTML, periodic discovery refresh,
and live reference parity remain partial.
