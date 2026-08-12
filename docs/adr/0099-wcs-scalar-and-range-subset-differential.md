# ADR 0099: WCS scalar and range-subset differential

## Status

Accepted for the selected WCS 2.0.1 core-profile coverages.

## Context

The live WCS suite covered RGB spatial and scaling behavior but did not prove scalar sample
preservation or single-band range selection. Imported GeoTIFF schemas use stable internal names
(`band-1`, and so on), while the reference sample publishes descriptive RGB component names.

## Decision

- Keep datastore band names stable and source-independent.
- At the WCS publication boundary, resolve the reference RGB/RGBA component aliases `Red band`,
  `Green band`, `Blue band`, and `Alpha band` to their color-layout positions.
- Continue to reject unknown, empty, duplicate, and repeated `RANGESUBSET` selections.
- Compare scalar and selected-band GeoTIFF results by decoded dimensions, CRS/affine semantics,
  sample type, and every sample value rather than encoded byte identity.

## Evidence

The six-request live differential suite now includes the scalar `nurc__Arc_Sample` coverage and
the `Red band` selection from `nurc__Img_Sample`. All six requests return HTTP 200 and every
decoded sample matches the reference exactly; normalized spatial error remains within the declared
tolerance. A server unit regression covers the published alias as well as native names and
duplicate rejection.

## Consequences

Core-profile clients can request the published sample RGB components while storage adapters retain
portable internal schemas. Arbitrary source-defined component metadata, slice aliases, unusual
sample layouts, and true response streaming remain pending.
