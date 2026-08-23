# ADR 0403: Fail-closed OGC CITE evidence intake

Schema 1 is superseded by the runner-attested contract in ADR 0445 and the seven-suite schema in ADR 0449.

## Status

Accepted for the core release profile. Actual external suite observations remain pending.

## Context

The machine-readable conformance matrix runs ten internal contract tests but deliberately keeps four
WMS, WFS, WMTS, and WCS external conformance cases on HOLD. A release gate must not turn an arbitrary
XML file or a report produced for another source/image into conformance evidence.

TEAM Engine emits TestNG XML, CTL XML, or EARL RDF/XML. These formats express verdicts differently:
TestNG uses root counters, CTL uses the first log as the overall verdict and integer result codes, and
EARL uses one `cite:TestRun` with summary counters.

## Decision

`tools/test-ogc-cite-evidence.ps1` accepts exactly seven bounded suite reports mapped to four
service-level CITE cases and a deny-unknown-fields,
strict-UTF-8, duplicate-key-free manifest with a 32-depth ceiling. The manifest binds the exact
source commit, candidate image digest, runner-environment
digest, pinned TEAM Engine version, suite identity/version, report size, and SHA-256. The pins come
from `docs/ogc-cite-suite-policy.json`; manifest and runner statement must both carry the recomputed
policy-byte SHA-256 and exactly match its TEAM Engine and seven ETS commits. Paths are
portable and confined beneath a non-symlink evidence root. One read lease supplies the same bounded
bytes to length/hash validation and parsing, preventing a file swap between those checks. XML parsing
prohibits DTDs and external resolution and enforces 32 MiB and 128-depth ceilings.

Release eligibility requires positive passes and zero failed, skipped, ignored, not-tested, warning,
or inherited-failure verdicts. The conformance matrix remains HOLD when external inputs are absent,
rejects partial argument sets, and reports PASS only after all seven reports validate against the
caller-supplied exact source and image identity.

## Consequences

The checked-in template is intentionally invalid until an operator replaces every placeholder from
one controlled run. The verifier and its mutation self-test are executable now, but CITE-001 through
CITE-004 remain pending until real external reports exist. Component signing and independent final
bundle verification remain separate required steps.
