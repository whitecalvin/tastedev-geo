# ADR 0332: Live reference baseline evidence

## Status

Accepted for the reachable core reference profile; candidate capability parity remains partial.

## Context

Checked-in fixtures were validated structurally but did not prove that the configured reference
server still produced them. PowerShell capture helpers also inherited an unrelated previous native
exit code after a successful script, allowing a caller to misclassify successful evidence as a
failure.

## Decision

- Explicitly reset the process-wide native exit code after successful reference capture, fixture
  validation, and live comparison scripts. Error paths continue to throw or exit non-zero.
- Add a live-reference runner that captures all 15 core baseline requests into the bounded evidence
  root, applies secret-value and response-shape validation, then requires exact status, media type,
  and semantic body equality with the checked-in baseline.
- Add optional exact mode to the comparison tool. Diagnostic comparison reports `HOLD` without
  changing existing callers; exact mode fails closed on any difference.
- Keep candidate comparison separate: catalog-rich Capabilities documents cannot be declared equal
  merely because status and media type match.
- Support manifest-driven POST only for bounded XML bodies up to 64 KiB, exact XML media types, and
  an explicit read-only OGC operation-root allowlist. Reject DTD/entity/processing-instruction
  hazards, write roots, non-XML media types, GET bodies, and unsafe paths before transport. Store
  only `${BODY_IN_MANIFEST}` in fixture metadata rather than duplicating request payloads.
- Validate captured method, POST body marker, and request media type against the manifest so a GET
  capture cannot be mislabeled as POST evidence.

## Verification

The reachable reference returns all 15 requests. Redacted fixture validation passes, and status,
media type, and semantic body comparisons are 15/15 exact. The specialized core differential matrix
passes all 13 automated cases and 67 requests while retaining three explicit pending cases.
The POST request-policy gate rejects four unsafe method/body profiles before network access. A
four-request WFS XML POST differential exercises the new transport and matches status, media type,
and semantic body 4/4.

## Consequences

Reference availability and fixture freshness now have reproducible live evidence. The broad live
candidate baseline has exact status and media type for all 15 requests but only seven exact bodies;
eight catalog-rich Capabilities bodies remain partial. Known-difference approval, authenticated
role parity, backend cancellation observability, and broader catalog parity remain release HOLD
items.
