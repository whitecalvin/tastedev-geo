# ADR 0120: Anonymous authorization has an independent live differential gate

## Context

The differential matrix previously grouped anonymous access and authenticated role policy under
one pending authorization case. The environment has no configured reference credentials, but it
can still prove the public/management boundary without inventing identities or exposing secrets.
Live capture also found that the candidate REST 401 used a different media type from GeoServer.

## Decision

Maintain a five-request anonymous corpus: WMS, WFS, WMTS, and WCS GetCapabilities must be allowed,
while the REST workspace collection must return 401. Compare exact status and base media type for
reference and candidate captures. Match the REST challenge media type and Basic realm to the
reference, with a server regression for both headers.

Track authenticated reader/administrator policy parity as a separate pending matrix case. It may
only run when the same non-secret identity/policy fixture can be provisioned on both servers; no
default credential or value from the environment is copied into fixtures.

## Consequences

The anonymous authorization boundary is reproducible live and no longer hidden inside a broader
pending claim. This does not prove authenticated role grants, workspace/layer policy combinations,
credential transport, or identity-provider behavior, so the aggregate differential release gate
remains on hold.
