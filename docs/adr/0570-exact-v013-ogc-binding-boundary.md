# ADR 0570: exact-v0.1.3 OGC binding boundary

## Status

Accepted locally on 2026-09-20. Official exact-candidate execution is separately authorized.

## Context

The active native release profile requires seven official OGC suites and source/binary binding.
The preserved seven-suite candidate, the later zero-skip WFS 2.0.2 candidate and the later zero-skip
WMTS 1.0 candidate all passed their declared local functional gates. None uses the signed v0.1.3
Windows binary or its dependency lock.

Relabelling one of those results as exact-v0.1.3 evidence would join results from different binaries
and violate the project's byte-identical reuse rule.

## Decision

- Preserve every passing historical result without modification.
- Reject evidence rebinding when source revision, dependency lock or binary digest differs.
- Require one fresh isolated fixture and one ordered execution of all seven pinned suites against
  the unchanged signed v0.1.3 binary.
- Treat candidate application source and qualification-tooling source as independent mandatory
  identities. A clean qualification commit may orchestrate an older immutable candidate only when
  the exact candidate binary and release source revision remain explicitly bound.
- Require authenticated forwarding and one attempt-local root for the WFS 2.0.2 and WMTS profiles.
  The candidate, environment file, data directory, history, cache and state paths must not escape
  that root.
- Verify each child manifest's candidate digest against the caller-pinned binary and retain SHA-256
  identities for TEAM Engine, common libraries, CTL and dependency archives in the aggregate record.
- Require zero failures and zero skips, including WFS 2.0.2 at 183/183 and WMTS 1.0 at 62/62.
- Do not start preflight, fixture creation or any official suite until a separate exactly-once
  authorization is recorded.
- Do not automatically retry a failed preflight or suite. Preserve its isolated resources and
  sanitized evidence.

## Evidence

- `docs/evidence/exact-v0.1.3-ogc-binding-assessment.json`
- `tools/test-exact-v013-ogc-binding-assessment.ps1`
- `.runtime/ogc-cite-candidate-set-8eacea7-r2/candidate-set-manifest.json`
- `.runtime/wfs20-cite-attempt-31/candidate/evidence/source-binary-binding.json`
- `.runtime/wfs20-cite-attempt-39/candidate/evidence/source-binary-harness-artifact-binding.json`

This decision is a local admission result, not OGC release evidence and not final acceptance.
