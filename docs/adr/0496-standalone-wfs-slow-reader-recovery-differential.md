# ADR 0496: WFS slow-reader disconnect recovery is a bounded HTTP contract

## Status

Accepted on 2026-08-27; standalone runner and clean digest-bound parity verified.

## Decision

Restore DIFF-013 as four bounded scenarios against the authenticated reference and one isolated
candidate. For each side and scenario, require HTTP 200, base media type `application/json`, and one
body byte. Pause for 250 milliseconds without consuming more data, then dispose the stream and
response. Use HTTP/1.1 exactly so response disposal closes the unfinished transfer consistently.
After all four scenarios, require a successful WFS GetCapabilities request through each unchanged
HTTP client.

This case proves only public HTTP survival after slow-reader disconnects. Backend statement
cancellation, timing, and permit release remain DIFF-016 observations. All nested request failures
map to fixed reference/candidate categories; endpoints, headers, bodies, and credentials are never
printed.

## Verification and consequences

The decision self-test rejects a changed stream dimension and either failed recovery. Source closure
requires the four-result cardinality, response-header streaming, both recovery observations, and
PASS marker. Live diagnostic execution passes every status, media, body-start, and follow-up
recovery observation. DIFF-013 is individually verified; the aggregate matrix remains HOLD for the
separately tracked cases. Clean source/digest-bound replay also passed from revision
`3db8f4d6b5bc6ce6801ad6f0c37c298344411edb` with candidate digest admission enabled.
