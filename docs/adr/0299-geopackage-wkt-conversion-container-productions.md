# ADR 0299: GeoPackage WKT conversion container productions

## Status

Accepted for GeoPackage CRS definition activation.

## Context

The common WKT checks validated `METHOD`, `PROJECTION` and `PARAMETER` elements independently, but
did not enforce the WKT2:2019 container grammar that orders those elements inside `CONVERSION` and
`DERIVINGCONVERSION`. `PARAMETERFILE` also had no keyword-specific validation. A structurally valid
tree could therefore reorder an operation method, use a file parameter in a map conversion, or put
non-identifier suffixes after conversion identifiers.

## Decision

- Require a non-empty quoted operation name and then exactly one method in every conversion.
  `CONVERSION` accepts `METHOD` or the compatible `PROJECTION` spelling; `DERIVINGCONVERSION`
  accepts only `METHOD`.
- Permit zero to 256 ordered `PARAMETER` children in `CONVERSION`. Permit zero to 256 ordered
  `PARAMETER` or `PARAMETERFILE` children in `DERIVINGCONVERSION`.
- Require each `PARAMETERFILE` to contain two non-empty quoted strings followed by at most 16 strict
  `ID` elements, and bound the document-wide number of each container/file production to 256.
- Once a conversion-level `ID` appears, allow only up to 16 further strict IDs. Reject legacy
  authority, reordered methods or arguments, duplicate methods and unrelated children.
- Require `CONVERSION` to be a direct `PROJCRS`/`PROJECTEDCRS`/`BASEPROJCRS` child and
  `DERIVINGCONVERSION` to be a direct child of one of the WKT2 derived CRS root keyword families.
  Require `PARAMETERFILE` to be a direct `DERIVINGCONVERSION` child. Quoted text is never
  interpreted as structure.

## Verification

Focused positive and negative cases cover both containers, the projection alias, parameter files,
ordering, identifier kinds, direct-parent placement and per-container plus document-wide resource
ceilings. The GeoPackage suite passes 80 tests with one explicitly external fixture ignored by the
generic command.

## Consequences

Conversion operation bodies and their direct placement now receive bounded grammar validation in
addition to the existing built-in EPSG semantic profile. Remaining CRS child placement/cardinality,
other operation forms and full CRS grammar remain separate work.
