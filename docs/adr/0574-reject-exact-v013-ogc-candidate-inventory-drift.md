# ADR 0574: Reject the exact-v0.1.3 OGC candidate for fixed-profile inventory drift

## Status

Superseded by ADR 0575 after the backend fixture binding was inspected.

## Context

Attempt 43 started exactly once from clean qualification revision
`ff6df21ed554bb79bafcbbf389b5fa7475a771c1`. The zero-state fixture, PostGIS runtime, authenticated
forwarding, WFS 2.0.2 readiness, lock migration and history/PostGIS binding all passed. The pinned
official WMS 1.1 suite then completed successfully with 63 passed, zero failed and zero skipped tests.

The fixed combined profile requires 88 passed tests. The 25-test difference is fully explained by the
candidate's advertised capability inventory: 7 rather than 19 layers, 8 rather than 20 styles and 7
rather than 8 SRS iterations. The twelve missing layers are the `cdf` and `cgf` feature groups. They
account for 12 missing layer iterations and 12 missing style iterations; the remaining difference is
one SRS iteration.

## Decision

- Do not lower the fixed 88-test WMS 1.1 contract to the observed 63-test subset.
- Reject the exact-v0.1.3 candidate for the complete combined OGC profile even though every test it
  advertised passed.
- Preserve the Attempt 43 container, volume, fixture and sanitized reports. Do not run the remaining
  six suites and do not retry the same binary in another attempt.
- Build and qualify a new candidate from a source revision that contains the complete fixed-profile
  capability inventory before another seven-suite execution is authorized.

This decision distinguishes protocol correctness for the advertised subset from release acceptance
for the project's fixed mandatory profile. It does not weaken applicability or cardinality policy.

## Superseding diagnosis

The imported data directory did contain the fixed `cdf/cgf` publications. They were removed from
the active runtime catalog because the attempt-local database contained only the WFS 2.0 `sf`
relations. ADR 0575 corrects that fixture/backend mismatch. Because no Rust compilation input
changed, the exact-v0.1.3 binary remains reusable after its digest is reverified; only a new
zero-state fixture and execution may establish conformance.
