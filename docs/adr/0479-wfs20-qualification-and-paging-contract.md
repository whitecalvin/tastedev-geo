# ADR 0479: Close WFS 2.0 qualification without weakening GeoServer parity

## Status

Accepted. A complete exact-source local seven-suite candidate set passes; signed
release component evidence remains required.

## Context

After direct embedded schema publication restored WFS 1.0 and 1.1, a fresh WFS
2.0 diagnostic passed 278 applicable assertions and failed 12. Ten comparison
requests used legal XML Schema `date` lexical values with a timezone suffix and
received HTTP 400. An invalid complex `gml:boundedBy` comparison returned the
CQL-specific `NoApplicableCode` mapping. The initial count-only result page
omitted the WFS 2.0 `next` link.

The paging defect also exposed a real compatibility boundary. GeoServer emits
navigation links for an explicitly selected first page, but adding
`STARTINDEX=0` to CQL extension requests changes its database execution plan
and therefore the natural row order. Treating all requests identically would
either fail the standard paging suite or lose exact reference parity.

## Decision

- Accept XML Schema `date` values with `Z` or a bounded `+/-HH:MM` timezone.
  Date-column comparison retains the represented calendar date, matching the
  parameterized PostgreSQL `date` cast used by the pushdown path.
- Distinguish malformed CQL from XML/FES processing errors. CQL keeps the
  non-disclosing reference `NoApplicableCode` contract; XML/FES processing
  failures use `OperationProcessingFailed`.
- Emit implicit first-page navigation for the standard WFS 2.0 GML/FES
  profile. GeoJSON and CQL extension requests emit navigation only after an
  explicit `STARTINDEX`, retaining GeoServer-compatible extension behavior.
- Preserve validated repeated selectors, filters, projection, output format
  and namespace parameters in `next` and `previous` links. GeoJSON links use
  the reference-compatible `next page` relation shape.
- The WFS reference differential uses explicit `STARTINDEX=0` only for the
  standard GML requests. It does not add paging to GeoJSON/CQL extension
  requests, so their original data ordering contract remains unchanged.

## Verification

- Failure-first date comparison rejected `2002-12-02Z` and timezone-offset
  forms; the bounded positive and negative lexical corpus now passes.
- The PostGIS planner accepts the same timezone-bearing date as a bound
  `date` parameter and never interpolates it into SQL.
- The HTTP boundary keeps malformed CQL at `NoApplicableCode` and maps invalid
  XML/FES to `OperationProcessingFailed`.
- A read-only reference probe proves that explicit `STARTINDEX=0` returns a
  `next` link.
- The final diagnostic release binary passes TEAM Engine WFS 2.0 at 290/290,
  with 522 official optional-profile skips and zero direct or inherited
  failures.
- The strengthened WFS reference differential passes all 13 requests with
  exact status, media type and semantic body equality.
- Workspace formatting, all-target/all-feature Clippy with warnings denied,
  all-target/all-feature tests and documentation tests pass.

## Consequences

WFS 1.0, WFS 1.1 and WFS 2.0 now each have fresh zero-error qualification
evidence, and exact source `1fd71b5` subsequently passed one new ordered
seven-suite candidate set together with the full differential and PostGIS
gates. The failed intermediate WFS 2.0 directories remain non-resumable
diagnostics and none were spliced into the successful set. The local manifest
remains deliberately release-ineligible until a hosted image digest, verified
runner signature and signed OGC component bind the same release source.
