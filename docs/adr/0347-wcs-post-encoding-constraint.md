# ADR 0347: WCS XML POST encoding constraint

## Status

Accepted.

## Context

All advertised WCS operations accept the bounded namespace-validated XML POST binding, while the reference also publishes one global `PostEncoding` constraint after its operations.

## Decision

- Publish one OWS `PostEncoding` constraint with the sole allowed value `XML`.
- Insert it after all dynamically advertised operations so the direct OperationsMetadata structure is deterministic.
- Do not advertise form, SOAP, or other POST encodings that the request parser does not implement.

## Evidence

- WCS 8 tests and document tests pass; formatting and all-target/all-feature Clippy with warnings denied pass.
- A fresh candidate capture has one Constraint, AllowedValues, and Value node, matching the reference, and the direct OperationsMetadata child sequence is exact.

## Consequences

Capabilities now describes the implemented POST encoding without overstating support. Remaining WCS document differences are version, profile, format, and CRS service-extension inventories.
