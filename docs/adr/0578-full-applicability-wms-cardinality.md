# ADR 0578: Bind WMS cardinality to the full-applicability catalog

## Status

Accepted locally after the preserved Attempt 48 result.

## Context

Attempt 48 built the clean `327251f1eb55836c492f00be48b71b03c4c3547a` optimized candidate exactly
once and passed every catalog, database, authentication, WFS 2.0.2, lock/history and WMTS
preflight. The pinned official WMS 1.1 suite then passed all 92 applicable tests with zero failures
and zero skips. The candidate-set wrapper rejected that valid result because it still required the
88 tests established by the older 19-layer catalog.

The catalog change is intentional and bounded. The full-applicability WFS profile adds
`sf:AggregateGeoFeature` and `sf:PrimitiveGeoFeature`. The resulting WMS inventory contains 21
advertised layers, 22 style occurrences, six unique style names and eight SRS iterations. WMS 1.1
therefore has `41 + 22 + 21 + 8 = 92` tests. The pinned WMS 1.3 suite applies two resource tests per
style occurrence, one test per unique style, two tests per layer and one test per SRS, so its fixed
cardinality is `131 + (2 * 22) + 6 + (2 * 21) + 8 = 231`.

## Decision

- Preserve Attempt 48 as a non-resumable rejected candidate set; do not splice its WMS report into a
  later run and do not execute its remaining six suites.
- Keep exact cardinality equality and zero-skip enforcement. Change the WMS 1.1 and WMS 1.3 fixed
  totals to 92 and 231; do not introduce ranges or lower-bound acceptance.
- Record the catalog inventory and both formulas in a checked-in machine-readable policy and verify
  that the candidate-set runner reads it as its single cardinality source.
- Before invoking TEAM Engine, fetch the candidate's live WMS 1.1 and WMS 1.3 capabilities through
  the authenticated forwarding boundary. Require the exact layer names, layer/style pairs, unique
  style names and CRS/SRS cardinality from the same policy. Inventory drift must stop with zero
  official suite invocations.
- Bind the cardinality-policy digest into the final candidate-set manifest and continuously verify
  that the policy file remains unchanged during execution.
- Reuse the Attempt 48 optimized candidate after rechecking its source/binary binding. This change
  affects only qualification policy and documentation, not Rust compilation inputs.
- Require a separately authorized zero-state Attempt 49 for another seven-suite execution.

## Consequences

The updated totals describe the current full-applicability fixture rather than weakening the older
profile. Cardinality can no longer drift independently between a policy document, preflight and the
post-suite verifier. Attempt 48 remains `release_evidence=false`; its container, volume, fixture and
sanitized results are preserved. GitHub workflows, signing, deployment and Revision 4 are outside
this work.
