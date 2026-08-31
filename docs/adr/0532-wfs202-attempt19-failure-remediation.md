# ADR 0532: WFS 2.0.2 attempt 19 failure remediation

## Status

Implemented and locally verified. Attempt 20 has not been built, created or executed.

## Context

Attempt 19 was preserved at 183 total / 149 pass / 24 fail / 10 skip. The failures grouped into
WFS 2.0.2 exception-envelope selection, managed and fixed stored-query behavior, PropertyIsNil,
QName-qualified self joins, stored-query locking and feature replacement. The ten temporal skips
were caused by PostgreSQL `date` values being serialized without the timezone required by ETS
1.43.

## Decision

- WFS 2.0.2 uses the OWS 1.1 exception envelope everywhere that WFS 2.0.0 does, including malformed
  raw KVP/XML admission paths and AcceptVersions negotiation.
- Create/DropStoredQuery accepts the supported WFS 2.0 corrigendum versions, managed expansion
  retains the negotiated version, and fixed-query inventory emits the canonical OGC HTTP query ID
  while continuing to accept the deprecated URN as input.
- FES `PropertyIsNil` lowers to the same typed null predicate as `PropertyIsNull`.
- Join validation resolves query-local QName aliases through the request namespace before matching
  canonical catalog types, including duplicate self-join sources.
- Stored-query LockFeature normalizes XML character whitespace before validating the feature ID.
- PostgreSQL calendar dates in the CITE fixture have a profile-defined UTC meaning. WFS GML emits
  the valid xsd:date lexical representation with `Z`; explicitly offset dates are preserved.

## Verification boundary

Focused parser, serializer, join, stored-query, lock and exception regressions pass. The fixture
contract and WFS 2.0.2 runner-binding verifiers pass. Workspace formatting, all-target/all-feature
Clippy with warnings denied, all-feature tests, standalone doc tests and `git diff --check` pass.

No official result or applicability evidence is promoted by these local tests. A source-bound
candidate, zero-state fixture and the official WFS suite remain a separate exactly-once attempt 20
approval boundary.

GitHub workflows, signing and revision 4 are outside this decision and were not executed.
