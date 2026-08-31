# ADR 0528: Digest-bound ETS 1.43 LockFeature response-node patch

## Status

Implemented, built once and statically verified. Attempt 18 has not been executed.

## Context

The WFS 2.0.2-only `LockFeatureTests#lockFeatureWithLockIdAndQuery` first issues a valid
LockFeature request and then retrieves its `lockId`. ETS 1.43 searches that response for
`wfs:FeatureCollection`, but a successful LockFeature operation returns
`wfs:LockFeatureResponse`. The resulting null dereference prevents the intended second request
from reaching the candidate.

## Decision

- Bind the patch to upstream revision `843c9f358d32cd5ef92c0dd5bbb6ff6c08f6092a`, its Git tree,
  source archive digest and normalized source-tree digest.
- Retain the previously approved RFC3339 and DOM-import patch as a separately digest-bound base.
- Change one Java source line in `LockFeatureTests.java`: select `WFS2.LOCK_FEATURE_RSP` instead of
  `WFS2.FEATURE_COLLECTION`. No status assertion, exception assertion, request, fixture or
  applicability rule changes.
- Build with pinned Maven 3.9.11 and Java 21 in offline mode. The five existing regression tests
  execute with zero failure, error or skip, and the artifact must contain all three patched class
  entries.
- Publish only local, `release_eligible=false` patch evidence. Applicability/component evidence
  remains unchanged until an authorized attempt 18 observes the official 183/183 result.

## Evidence

- Policy: `docs/ogc-cite-wfs20-143-lockfeature-response-patch-policy.json`
- Patch: `tools/ogc-cite-patches/wfs20-1.43/lockfeature-response-node.patch`
- Manifest: `.runtime/ogc-cite-harness-patches/wfs20-1.43-rfc3339-dom-lock-v3/wfs20-1.43-rfc3339-patch-manifest.json`
- Artifact SHA-256: `54d567ad59574dc4ef4031664e733d00a494f0076c34365b9e870ba0c4ac2b67`

The build invocation count is one. No official suite, GitHub workflow, signing or revision 4 work
was started.
