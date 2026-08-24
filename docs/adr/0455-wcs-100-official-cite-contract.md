# ADR 0455: WCS 1.0 official CITE contract

## Status

Accepted for the local core-profile qualification boundary on 2026-08-23.

## Context

The pinned ETS WCS 1.20 suite contains its tests in `wcs.xml` and the
`wcs:coords-from-envelope` helper in a second package file, `wcs-functions.xml`. Loading only the
test file produced a TEAM Engine extension-function failure before valid GetCoverage requests could
be evaluated. Successful GeoTIFF responses also place binary bytes in transient TEAM Engine XML
logs, so a strict XML-only reporter could not materialize a result even when the executed assertion
had a valid outcome.

The service also lacked several WCS 1.0 wire contracts exercised by the official suite: lower-version
negotiation, update-sequence exceptions, the unqualified legacy exception envelope on malformed
generic OWS requests, required GetCoverage parameters, advertised CRS restrictions, partial BBOX
clipping, and resolution-based grid sizing.

## Decision

- Load the exact pinned WCS CTL package directory, which contains exactly the official test and
  helper package files, while retaining the pinned repository/commit and archive checks.
- Keep transient logs private. Parse strict XML first; only for malformed response-bearing logs,
  construct a bounded structural analysis copy from validated test boundaries and final result
  markers. Reject unexpected trailing structure and never publish raw response bytes.
- Negotiate WCS GetCapabilities requests below version 2 to the supported 1.0.0 response. Start the
  runtime update sequence at zero, return `CurrentUpdateSequence` for equality and
  `InvalidUpdateSequence` for a newer request, and preserve older-request capabilities behavior.
- Emit WCS 1.0 `ServiceExceptionReport` with `application/vnd.ogc.se_xml` whenever the raw bounded
  KVP identifies WCS 1.0, including malformed REQUEST names sent through the generic OWS path.
- Require FORMAT, CRS, and either BBOX or TIME for WCS 1.0 GetCoverage. Accept only the advertised
  request/response CRS, clip partially overlapping BBOX values, reject disjoint or malformed bounds,
  and support either WIDTH/HEIGHT or positive RESX/RESY within the configured pixel budget.

## Evidence and consequences

Preserved diagnostic runs advanced from 28/39 in r15 to 74/80 in r20 without reusing a failed output
directory. Fresh r21 executes the complete official suite: 80 passed, zero failed, and zero inherited
failures. Runner security self-tests, the execution-policy test, formatting, workspace
all-target/all-feature Clippy with warnings denied, workspace all-feature unit tests, and documentation
tests pass.

This evidence is local and unsigned. `CITE-004` therefore remains `external-pending` until it is bound
to the same immutable candidate as the other six zero-error reports, independently verifies the
runner signature, and is included in a signed OGC component. It does not authorize the operator-manual
revision 4 endurance run or promote overall release readiness from HOLD.
