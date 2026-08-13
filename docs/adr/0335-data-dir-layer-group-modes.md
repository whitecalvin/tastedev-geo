# ADR 0335: Data-dir layer-group modes

## Status

Accepted for the read-only WMS core profile.

## Context

The configured GeoServer data directory contains layer groups whose members and styles are stored
as catalog identifiers. WMS differential inspection shows that only the `NAMED` group is published
as a requestable layer with nested members. `SINGLE` documents remain catalog configuration but do
not add a separately requestable WMS layer.

## Decision

- Parse layer-group XML with the same bounded, DTD-free, entity-safe policy as other catalog XML.
- Resolve published layer and style identifiers through bounded maps built from already imported
  catalog documents; unresolved members prevent group publication.
- Preserve `NAMED` and `SINGLE` as an explicit serialized catalog enum. Existing serialized and REST
  created groups default to `NAMED` for compatibility.
- Expand only `NAMED` groups for GetMap/FeatureInfo and publish only those groups in WMS
  Capabilities. `SINGLE` groups are not directly requestable.
- Keep unsupported modes and unresolved references as fixed non-disclosing import issue codes.

## Verification

Focused catalog import and WMS mode tests pass. Configured diagnostics import three of four group
documents; the remaining document references a layer excluded by the bounded core coverage-store
profile and is retained as `layer-group-layer-not-imported`. The active named group has the same
five-member WMS hierarchy shape observed in the live reference. A fresh candidate capture matches
the reference Layer totals and hierarchy exactly: 29 layers, 28 named layers, two containers and
23/5 direct children. Focused server REST CRUD and atomic graph validation also passes.

## Consequences

Layer-group mode and member resolution are no longer discarded during read-only import. Other
GeoServer group modes, unresolved coverage members, bounds/style metadata, REST mode mutation and
full live document parity remain partial.
