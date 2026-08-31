# ADR 0527: Opt-in WFS 2.0.2 corrigendum execution profile

## Status

Implemented and locally verified. Attempt 18 and the official suite have not been executed.

## Context

Attempt 17 proved the WFS 2.0.0 profile at 183 total, 158 passed, zero failed and 25
applicability skips. The full-applicability fixture closes 24 fixture conditions. The final
LockFeature assertion is selected by ETS 1.43 only when the initial capabilities document reports
WFS 2.0.2. Making 2.0.2 the unconditional default would silently change the established 2.0.0
release contract and would also break clients that explicitly select 2.0.0.

## Decision

- WFS 2.0.2 is an explicit runtime profile enabled only by `GEOSERVER_RS_WFS_202=true`.
- The profile defaults an unversioned GetCapabilities request to 2.0.2, advertises both 2.0.2 and
  2.0.0, and preserves client-ordered AcceptVersions negotiation and explicit 2.0.0 requests.
- WFS 2.0.2 reuses the WFS 2.0 namespace, GML 3.2, filters, joins, transaction, locking, durable
  history and streaming implementations while retaining the negotiated version in response and
  schema links.
- A 2.0.2 LockFeature request that combines `lockId` and query children returns HTTP 400 with
  `OperationParsingFailed`. The existing 2.0.0 contract remains `InvalidParameterValue` at
  `LOCKID`.
- The official runner exposes a suite/target-confined switch, injects the profile only into the
  isolated candidate process, and records the choice in its execution manifest.
- Applicability policy and component evidence cannot change until an authorized zero-state
  observation proves 183/183 with the same source-bound binary.

## Harness precondition

Source review found that ETS 1.43's selected LockFeature test reads a `FeatureCollection` lockId
after issuing a successful LockFeature request, while the protocol response used by the other
locking tests is `LockFeatureResponse`. This is a pre-request harness-path blocker for the new
assertion. No harness source was changed in this work. Attempt 18 requires either a corrected
upstream artifact or separate approval for a minimal digest-bound patch before its exactly-once
execution is authorized.

## Consequences

The 2.0.0 default remains backward compatible, and the 2.0.2 execution identity is explicit and
machine-verifiable. Static and complete Rust verification is required before requesting the next
execution approval. GitHub workflows, signing and revision 4 remain outside this decision.
