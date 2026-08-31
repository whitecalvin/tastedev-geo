# ADR 0553: WMTS exception media parity

## Status

Accepted on 2026-08-31 after a live reference-backed DIFF-014 comparison.

## Context

The WMTS matrix-boundary differential returned semantically identical OWS exception documents
from GeoServer/GWC and TasteGeo, but the response media types differed. GeoServer/GWC returned
`text/xml`; TasteGeo returned `application/xml`. This caused DIFF-014 to fail despite exact body
semantics.

The mismatch affected both parsed WMTS request failures and failures detected while constructing
the request context. Successful capabilities and tile representations were not affected.

## Decision

- Return `text/xml` for WMTS exception documents.
- Keep WMS exception media behavior and WFS/WCS exception media behavior unchanged.
- Apply the same media contract to early WMTS parse failures and operation-level failures.
- Preserve a focused HTTP regression for an out-of-range tile matrix request.

## Verification

- The regression failed before the implementation change because the response was
  `application/xml` and passed after the change.
- The focused server HTTP and exception-contract tests pass.
- A current-source local candidate passes the reference-backed DIFF-014 comparison with exact
  status, media type and body semantics (`CAPTURE_COUNT=1`).

This local functional correction does not authorize or replace an official WMTS CITE rerun,
GitHub workflow, signing, deployment or revision 4.
