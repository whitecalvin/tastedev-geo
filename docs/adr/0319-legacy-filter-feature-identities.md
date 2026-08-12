# ADR 0319: Legacy Filter Encoding feature identities

## Status

Accepted for the WFS 1.0 and 1.1 core read profile.

## Context

OGC Filter Encoding 1.1 retains `FeatureId` with a `fid` attribute for feature identity and also
defines `GmlObjectId` with a GML `id` attribute. The shared parser only accepted the FES 2.0
`ResourceId`/`rid` spelling, so an otherwise standard WFS 1.x `FILTER` KVP identity predicate was
rejected even though the equivalent `FEATUREID` KVP path was implemented.

## Decision

- Parse `FeatureId`/`fid`, `GmlObjectId`/`id`, and `ResourceId`/`rid` as versioned wire spellings of
  the shared bounded feature-identity expression.
- Allow one or more identity elements under a Filter and lower multiple identities to one `Or`.
- Require an empty element body and the identity-specific required attribute, at most 512 identifier
  bytes, and the existing ASCII-safe identifier alphabet. Legacy FeatureId/GmlObjectId accept no
  extra attributes; FES 2.0 ResourceId follows the separately validated optional version-selector
  profile in ADR 0321. Reject mismatched attributes, traversal characters, and non-identity siblings.
- Reuse the same datastore predicate, output bounds, and authorization-selected type as other
  GetFeature filters; do not add an alternate query execution path.

## Verification

Filter tests cover FES 2.0 ResourceId and mixed legacy FeatureId/GmlObjectId parsing, evaluation, and
malformed attributes. WFS tests plan a two-FeatureId standard `FILTER` KVP for both WFS 1.0 and 1.1.
An authenticated HTTP regression sends a WFS 1.1 FeatureId filter and verifies exact selection of
the second row while excluding the first.

## Consequences

Legacy clients can use their standard XML identity predicates through HTTP GET without switching to
the GeoServer `FEATUREID` convenience parameter. Namespace/version-strict rejection of legacy ID
spellings in FES 2.0 and the broader legacy Filter Encoding conformance matrix remain pending and
must not be inferred from this shared syntax support.
