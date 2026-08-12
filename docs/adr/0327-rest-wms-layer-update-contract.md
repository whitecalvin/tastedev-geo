# ADR 0327: Cascaded WMS layer update contract

## Status

Accepted for the native-metadata update profile.

## Context

The source WMS layer controller updates an existing cascaded resource while preserving its path
identity and store/workspace ownership. The Rust catalog currently represents the native layer name
and CRS, but not every GeoServer `WMSLayerInfo` field or disabled-resource state. An update contract
must therefore mutate only represented state and reject unsupported semantics explicitly.

## Decision

- Support bounded strict JSON and safe XML PUT documents on workspace-wide and store-scoped WMS
  layer item routes.
- Preserve the path name, workspace, and external WMS store identity. A conflicting document name,
  namespace, or store fails before catalog publication.
- Allow non-empty native-name changes and canonical supported CRS changes in one validated,
  persist-before-publish catalog snapshot.
- Accept omitted or true `enabled`; return not implemented for false because the catalog does not
  represent disabled resources independently of publication.
- Return not implemented for the source `calculate` option until native and geographic bounds are
  represented and can be recomputed truthfully.
- Reject unknown JSON/XML fields, DTD/entity input, invalid Boolean values, invalid CRS identifiers,
  media mismatches, and oversized documents without mutation.
- Require the default-deny workspace `wmslayers` write grant and shared catalog mutation gate.

## Verification

Contract tests cover strict JSON, safe nested XML references, unknown fields, DTD rejection, and
Boolean parsing. An authenticated HTTP regression updates native name and CRS, verifies one catalog
generation increment, and proves disabled, rename, and calculate requests leave that generation
unchanged. Related formatting and all-target/all-feature Clippy checks pass with warnings denied.

## Consequences

Represented cascaded layer metadata can be updated atomically without claiming unsupported
GeoServer fields. Disabled state, bounds calculation, create/available discovery, HTML, and live
reference parity remain partial.
