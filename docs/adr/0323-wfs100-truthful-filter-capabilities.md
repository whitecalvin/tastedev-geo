# ADR 0323: Truthful WFS 1.0 filter capabilities

## Status

Accepted for WFS 1.0.0.

## Context

Filter Encoding 1.0 uses a capability grammar distinct from 1.1: underscored element names,
operator elements rather than named operator entries, and no Id capability section. The previous
WFS 1.0 document emitted only functions using 1.1-style names, so it was neither schema-shaped nor
an accurate description of the executable filter subset.

## Decision

- Emit the Filter Encoding 1.0 `Spatial_Capabilities` and `Scalar_Capabilities` sequence with the
  exact underscored element vocabulary from the bundled 1.0 schema.
- Advertise executable Disjoint, DWithin, Beyond, Intersect, Within, Contains, and BBOX spatial
  operators. Filter Encoding 1.0 deliberately names the request predicate `Intersects` and its
  capability marker `Intersect`; the implementation executes that predicate. Do not advertise
  Equals, Touches, Crosses, or Overlaps until they are executable.
- Advertise logical operators, simple comparisons, Between, Like, NullCheck, simple arithmetic, and
  the three allowlisted single-argument string functions using `Function_Names`/`Function_Name`.
- Do not add the Filter Encoding 1.1 Id capability section to a 1.0 document. FeatureId remains
  executable even though the 1.0 capability schema has no corresponding declaration section.

## Verification

WFS unit and authenticated HTTP dispatch tests verify the 1.0 element grammar, representative
capabilities, allowlisted functions, and absence of unsupported topology and Id sections. Related
WFS/server all-target/all-feature Clippy checks pass with warnings denied and formatting is clean.

## Consequences

WFS 1.0 clients receive a schema-shaped, truthful filter profile distinct from WFS 1.1. Live
reference differential and external schema-validation evidence remain release-gate work.
