# ADR 0178: effective read-only global settings profile

## Status

Accepted for the core profile.

## Context

The pinned `SettingsController` reads and updates global settings and contact
information in JSON, XML, and HTML. Its full model includes decimal formatting,
online/proxy resources, contact details, image-processing controls, and coverage-access
threading. GeoServer-RS does not yet have one atomic settings snapshot that applies all
of those values across every serializer and backend.

Returning imported values that are not actually enforced would make the management API
misleading. Returning configured URLs or contact data without a defined exposure policy
could also disclose deployment information.

## Decision

- Implement authenticated GET aliases for `/rest/settings` with JSON, XML, and HTML
  representations under a distinct default-deny `REST/settings` read grant.
- Report only effective invariant core behavior: UTF-8 response encoding, non-verbose
  public errors, and non-verbose exception responses.
- Omit `numDecimals`, online/proxy resources, contact, JAI/image processing, and coverage
  access fields until they are both atomically configurable and used by every relevant
  execution path.
- Do not add PUT or contact mutation endpoints before validate-persist-publish and
  secret/exposure boundaries exist. Shared response, authentication, and audit limits
  continue to apply.

## Consequences

Operators can inspect a truthful safe subset without receiving invented settings or
deployment metadata. Full global/workspace settings lifecycle, contact representations,
formatting integration, and authenticated live differential evidence remain pending;
therefore `REST-DISC-052` and `REST-001` stay partial.
