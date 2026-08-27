# ADR 0405: Differential compatibility component evidence assembly

## Status

Accepted. A new clean immutable source execution and cryptographic signature remain pending.

## Context

The current live differential matrix contract executes 17 cases and 76 requests, and a separate PostGIS runner
checks status, media type, and result cardinality against the reference server. Those PASS markers
were useful diagnostics but did not produce the five fixed `differential-compatibility` component
checks or bind them to one source revision, candidate image, reference environment, PostGIS fixture,
runner environment, and known-difference policy.

Known differences were also documented only in Markdown. That was insufficient for rejecting a
pending or expired approval during release component assembly.

## Decision

Keep `docs/known-differences-policy.json` as the machine-readable release policy. Its verifier uses
bounded strict JSON, exact schemas, unique IDs, non-expired approvals, and requires every resolved
entry to point to the corresponding automated live matrix case. Pending entries make release mode
fail closed. The human Markdown and this manifest must change together.

`tools/write-differential-compatibility-component-evidence.ps1` requires an exact clean Git revision,
a digest-verified prebuilt candidate binary, and opaque SHA-256 identities for the candidate image,
reference environment, PostGIS fixture, and runner environment. The writer forces every nested
candidate capture to execute that same prebuilt binary instead of rebuilding an unbound debug
binary, and verifies its bytes again after the run. It runs the complete release-mode matrix and the dedicated reference-backed
PostGIS differential exactly once, validates all case and request cardinalities, snapshots both
policies, and materializes the fixed `same-identity`, `postgis-results`, `cancellation-timeout`,
`core-services`, and `known-differences` artifacts. The generic component gate emits only a complete
PASS report into a new output directory.

## Consequences

Synthetic self-tests prove the five-check contract, distinct artifacts, fixed-policy evaluation,
independent signature-verifier input compatibility, missing-check rejection, and overwrite
rejection. A binary-digest mutation also fails before candidate startup. The self-tests do not contact
either server and are not release evidence. Actual use intentionally
reruns the full live qualification once for a new clean immutable release source; it must not be run
while another qualification or endurance workload is active. The resulting report still requires a
trusted signature and independent cryptographic verification before final bundle assembly.
