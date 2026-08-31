# ADR 0543: WFS 2.0 zero-state data copy boundary

## Status

Accepted on 2026-08-31.

## Context

Attempt 25 stopped before its candidate build because an orchestration command combined a wildcard
with PowerShell `Copy-Item -LiteralPath`. The failed attempt remains preserved and must not be
repaired in place.

## Decision

Add `tools/initialize-wfs20-cite-data-dir.ps1` as the fail-closed copy boundary for later attempts.
It enumerates concrete source children and copies each concrete path with `-LiteralPath`. The
destination must be an existing, empty, non-linked directory confined to the repository `.runtime`
root. Linked source entries are rejected and a canonical file-count and SHA-256 tree binding must
match after copying.

The self-test copies nested files and a literal bracketed filename into an isolated temporary
runtime directory, verifies its digest, and proves that a repeated copy into a non-empty destination
is rejected.

## Consequences

Attempt 25 remains a pre-build failure with all execution counts at zero. This change does not
create Attempt 26, build a candidate, start Docker, run authenticated preflight or invoke an
official suite. Attempt 26 remains a separate exactly-once approval boundary.

