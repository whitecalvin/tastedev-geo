# ADR 0313: GeoPackage WKT2 compound component semantics

## Status

Accepted for GeoPackage WKT2 CRS definition activation.

## Context

The `COMPOUNDCRS` parser required complete non-nested single CRS components but accepted any set of
different component strings. ISO 19111 constrains spatial compound CRSs to independent components
without duplicate or redundant axes. A geographic or projected horizontal system combined with a
second horizontal system, two vertical systems, or a three-dimensional geographic system plus a
vertical system is therefore not a valid compound CRS merely because each component is valid alone.

## Decision

- Classify every complete WKT2 component as horizontal 2D, vertical, near-vertical engineering 1D,
  other spatial, parametric or temporal from its direct root coordinate system.
- Permit the ISO 19111 spatial pairs horizontal 2D plus vertical, horizontal 2D plus near-vertical
  engineering 1D, and near-vertical engineering 1D plus vertical in either sequence. A single spatial
  component may be combined with temporal components.
- Permit parametric components with spatial components only when the spatial combination contains a
  horizontal 2D component. Independent multi-parametric and multi-temporal definitions remain
  syntactically representable.
- Reject two horizontal systems, two vertical systems, redundant height axes and every spatial group
  containing more than two components.
- Canonicalize keyword case and whitespace outside quoted text before duplicate comparison, while
  preserving case-sensitive quoted names. Keep the WKT1 `COMPD_CS` head/tail behavior compatible with
  OGC 01-009, whose legacy grammar explicitly permits arbitrary CRS type pairs.

## Verification

Positive tests cover horizontal-plus-vertical, near-vertical-engineering-plus-vertical,
spatio-parametric, two distinct temporal systems and spatio-temporal combinations. Negative tests
cover canonical duplicates, two horizontal systems, horizontal plus engineering-horizontal,
geographic 3D plus vertical, two vertical systems and vertical plus parametric. Both focused tests
pass, as do the 103-test GeoPackage suite with 102 passed and one external fixture ignored, related
Clippy with warnings denied, the cross-store semantic test, the server catalog-to-WFS test, and the
configured deployment GeoPackage activation with an unchanged source digest.

## Consequences

GeoPackage activation now rejects structurally valid but axis-redundant WKT2 compound CRSs. Proving
that differently identified parametric or temporal components are physically independent still
requires an external authority registry and remains partial. This change does not claim custom CRS
transformation or method-specific operation equivalence.
