# ADR 0445: Bind OGC CITE suite identity to a verified runner statement

- Status: accepted
- Date: 2026-08-23
- Amended by: ADR 0449 (seven-suite cardinality and source-commit binding)

## Context

OGC CITE evidence schema 1 bound raw XML bytes and required passing TestNG, CTL, or EARL verdicts,
but `suite_id`, `suite_version`, TEAM Engine version, and the declared service-version profile lived
only in the operator-authored manifest. The raw formats do not expose one portable mandatory field
covering all of those identities. Keeping the same passing XML and digest while relabelling its
manifest suite was therefore accepted. A passing report from a different ETS could be presented as
WMS, WFS, WMTS, or WCS evidence.

## Decision

Replace external CITE manifest schema 1 with schema 2. Require a bounded strict-JSON runner
execution statement containing the exact source, candidate image, TEAM Engine version, runner
environment, opaque runner identity, and the complete report records required by the current CITE
evidence schema. Require a detached
runner signature file plus byte/hash bindings, `verified` status, and distinct opaque runner and
verifier identities with a trust-root digest. The intake verifies both files, exact statement to
manifest identity, and field-for-field report equality before accepting any XML verdict.

The conformance component writer snapshots the statement and signature around assembly and
materializes the attestation record, complete execution statement, and signature bytes into every
external service check. ADR 0449 additionally binds both documents and every external service artifact
to the exact bytes of `docs/ogc-cite-suite-policy.json`. Final component signing therefore covers the
runner provenance and fixed suite policy rather than only self-declared manifest strings. Older
schemas are rejected. The checked-in template remains HOLD-safe with `not_verified`, zero bytes, and
no fabricated external files.

## Consequences

Changing a suite ID, suite version, service profile, report path, byte count, or digest without a
new verified runner statement is rejected. A self-test fixes the former suite-relabel acceptance as
a regression. The contract still does not perform an OGC run or impersonate an accredited runner;
actual ETS execution, detached signing, independent signature verification, and all seven passing
raw reports remain external requirements.
