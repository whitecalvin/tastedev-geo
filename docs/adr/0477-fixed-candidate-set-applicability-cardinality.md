# ADR 0477: Fixed candidate-set applicability cardinality

## Context

The exact `05957dc` candidate passed the complete live differential matrix and separate PostGIS
parity. Its fresh seven-suite execution ran while the isolated combined PostGIS fixture was no longer
available. The candidate remained live but published an empty catalog. WMS 1.1 and WMS 1.3 then
reported zero failures with only 59 and 163 applicable passes, instead of the qualified combined
profile's 88 and 222. WFS 1.0 exposed the missing fixture by failing with an empty FeatureTypeList.

The candidate-set verifier required zero errors and a positive pass count, so a conditional suite
could silently reduce its applicable assertion set when the fixture disappeared.

## Decision

Bind the ordered candidate set to the exact applicable result cardinalities proven by the accepted
combined catalog:

- WMS 1.1: 88 pass, 0 skip.
- WMS 1.3: 222 pass, 0 skip.
- WFS 1.0: 290 pass, 0 skip.
- WFS 1.1: 99 pass, 0 skip.
- WFS 2.0: 290 pass, 522 official optional-profile skips.
- WMTS 1.0: 45 pass, 17 official optional-profile skips.
- WCS 1.0: 80 pass, 0 skip.

Each execution manifest must match its exact total, pass and skip counts in addition to the existing
zero-error, CTL/EARL reconciliation, source, candidate, suite-policy and immutable-file checks. A
zero-error under-cardinality result is invalid suite output and cannot advance the set.

## Verification

A failure-first self-test demonstrated that the previous verifier accepted a syntactically valid
zero-error under-cardinality manifest. After implementation, the same input is rejected while the
exact positive manifest passes. Candidate-set self-tests, static policy wiring and the seven-suite
cardinality policy pass. The `05957dc` failed checkpoint remains preserved and was not rerun.

## Consequences

Conditional suite selection can no longer turn loss of the combined fixture into misleading PASS
evidence. The runner contract is deliberately specific to this qualified catalog; any intentional
fixture/profile change requires a reviewed cardinality update backed by a new failure-first run.
The isolated container engine is currently unavailable, so fixture restoration and a fresh complete
candidate set remain HOLD. Shared GeoServer, PostGIS and data directory were not changed.
