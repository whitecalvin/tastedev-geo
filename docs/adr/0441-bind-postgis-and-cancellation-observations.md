# ADR 0441: PostGIS and cancellation observation evidence binding

## Status

Accepted.

## Context

The differential component retained aggregate PostGIS exact-match counts and the DIFF-016 matrix
contract, but omitted the individual PostGIS comparison results and the observed backend
cancellation outcomes. A signed aggregate could therefore hide which result matched or whether the
reference and candidate shared the same early response/failure category.

## Decision

The reference-backed PostGIS runner emits one bounded, non-sensitive result record per feature type.
Each record contains only its sequential index, exact-match flags, response status, base media type,
and matched count. The component writer requires exact cardinality, sequential indexes, strict
booleans, bounded status/media/count syntax, and reference/candidate equality before creating an
artifact. It materializes every accepted record in `postgis-results`.

The DIFF-016 runner requires both sides to observe lock wait, disconnect cancellation, and follow-up
recovery, and now also requires the same bounded early status, failure, and category. The aggregate
matrix forwards those safe markers. The component writer validates and materializes the complete
two-sided observation in `cancellation-timeout`.

The writer's self-test must reject an inexact PostGIS record and a mismatched cancellation
observation without creating either output directory. Published nested observations are compared
exactly with the accepted inputs before the component gate runs.

## Consequences

A future signed differential component will expose the concrete PostGIS and cancellation outcomes,
not only aggregate PASS counts. These local validation and self-test results are not live release
evidence; one clean immutable-source live execution, signature, and independent verification remain
required.
