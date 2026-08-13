# ADR 0336: OWS duplicate-parameter envelope

## Status

Accepted for the core OWS KVP profile.

## Context

The live reference and candidate rejected duplicate common KVP parameters with the same status,
media type and exception code, but differed in the OWS envelope, locator case and diagnostic text.
The parser discarded the conflicting values before producing the exception.

## Decision

- Retain the already bounded decoded values only in the duplicate-parameter parse error.
- Serialize the locator using the reference lower-case parameter spelling and produce the stable
  single-value diagnostic with the conflicting values escaped by the XML serializer.
- Serialize service-neutral failures as an OWS 1.0.0 ExceptionReport with the standard XML Schema,
  OWS, XSI and schema-location declarations.
- Continue using the separate WMS ServiceExceptionReport path where WMS-specific dispatch requires
  it.

## Verification

All six `ogc-common` unit/doc tests and all-target/all-feature Clippy with warnings denied pass. A
fresh 15-request live comparison improves semantic body equality from 7/15 to 8/15 and removes
`ows-duplicate-service-observation` from the difference set while preserving 15/15 status and media
type equality.

## Consequences

Duplicate common KVP diagnostics now match the captured reference. Other service-neutral exception
versions and the remaining seven Capabilities-shaped differences remain under differential review.
