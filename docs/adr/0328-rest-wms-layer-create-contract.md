# ADR 0328: Cascaded WMS layer create contract

## Status

Accepted for the explicit configured-layer create profile.

## Context

GeoServer can initialize a new cascaded WMS resource from a live store. The Rust external WMS store
bootstrap currently configures discovered layers but does not retain a separate unconfigured
capabilities inventory. It can nevertheless create a removed or otherwise explicit resource when
the request supplies the native identity and CRS needed by the catalog.

## Decision

- Support POST on workspace-wide and store-scoped WMS layer collections with bounded strict JSON or
  safe XML documents.
- Require an existing namespace and external WMS store. The workspace-wide route requires the store
  in the document; the store-scoped route permits it to be omitted but rejects a mismatch.
- Require a non-empty native name and canonical supported CRS instead of fabricating metadata that
  would normally be initialized from live capabilities.
- Create the coverage resource and publishing layer in one validated, persist-before-publish catalog
  snapshot. Reject resource or layer identity conflicts without publication.
- Preserve the source controller behavior that newly created resources are enabled, regardless of
  an input false value, because the current catalog represents configured publication rather than a
  separate disabled resource state.
- Return the created local name as bounded plain text with a scope-correct Location and catalog
  generation header.
- Require the default-deny workspace `wmslayers` write grant and shared mutation gate.

## Verification

An authenticated HTTP regression deletes a configured resource, recreates another in the retained
external WMS store, checks the Created status and store-scoped Location, and verifies one atomic
generation increment with both resource and layer present. Missing namespace/store, mismatched
scope, invalid documents, missing native metadata, invalid CRS, and conflicts use existing stable
error branches. Related formatting and all-target/all-feature Clippy checks pass with warnings
denied.

## Consequences

Explicit configured-layer creation is available without pretending that remote available-layer
discovery exists. Automatic metadata/bounds initialization, available listing, disabled state,
HTML, and live reference parity remain partial.
