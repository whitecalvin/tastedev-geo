# ADR 0451: Run official OGC CITE through the TEAM Engine console

- Status: accepted
- Date: 2026-08-23

## Context

The exact-source preparation from ADR 0450 proves that TEAM Engine and all seven ETS repositories
can be built, but it does not execute a conformance suite. The earlier all-in-one experiment selected
interactive suite definitions, could wait indefinitely for form input, and did not establish a
single report format compatible with the release evidence contract. On Windows, TEAM Engine also
writes one `log.xml` per CTL result and its reporter cannot consume that tree unless the documents
are aggregated with their original base locations.

## Decision

Use the official `com.occamlab.te.Test` console entry point with exactly one non-interactive CTL
source and pinned suite QName for each of WMS 1.1.1, WMS 1.3.0, WFS 1.0.0, WFS 1.1.0, WFS 2.0.0,
WMTS 1.0.0, and WCS 1.0.0. Parameter-based suites receive bounded command-line parameters through
`ProcessStartInfo.ArgumentList`; form-based suites receive a create-new XML form. All executions are
anonymous read-only and bounded by timeout, log size, report size, archive-entry count, and
uncompressed archive size.

The runner verifies the prepared manifest and exact Git HEADs before using the built console, CTL,
and dependency archives. It extracts ZIP files itself with traversal, duplicate, link, cardinality,
per-entry, and total-size rejection. It never invokes a shell, batch file, `Invoke-Expression`,
`Start-Process`, or `Expand-Archive`. Candidate processes use an owned environment, loopback-only
listener, readiness gate, and verified cleanup.

For the Windows report path, materialize the bounded CTL log tree into `report_logs.xml`, ordering the
root result first and preserving an `xml:base` for every original log. Then invoke the official
`com.occamlab.te.ViewLog` reporter and publish EARL RDF/XML. CTL result codes and the single EARL
`TestRun` aggregate are both parsed and cross-recorded. The publication contains only a sanitized
runner log, CTL summary, EARL report, and execution manifest. Exact, XML-escaped, HTML-encoded, and
URI-encoded sensitive representations are removed before publication. The target URL is never
materialized in the manifest.

`SUPPLY-048` binds the console policy and dynamic runner self-tests to the automated security matrix.
The self-tests prove malicious archive traversal rejection and encoded-sensitive-value removal. The
release evidence templates use `earl-rdfxml` with `.rdf` paths so verifier format and extension cannot
diverge.

## Consequences

The official console path is now the only supported local CITE execution path. A qualified WMS 1.3.0
reference run produced 309 direct passes, 43 direct failures, and 14 inherited failures; the
candidate produced 158 direct passes, 158 direct failures, and 22 inherited failures. These results
prove the runner and report pipeline, not conformance. Every suite remains HOLD until an exact-source
candidate run has zero direct, inherited, skipped, and not-tested failures and its seven signed raw
reports are assembled into component evidence. Revision 4 is independent and is not started by this
runner.
