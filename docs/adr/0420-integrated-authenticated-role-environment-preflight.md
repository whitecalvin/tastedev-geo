# ADR 0420: Integrate authenticated role environment preflight

- Status: accepted
- Date: 2026-08-22

## Context

The shared environment checker validated six source, path, reference, and PostGIS settings but omitted
the four authenticated reader/administrator settings required by role, PostGIS-reference, and backend
cancellation differentials. Callers therefore had to repeat ad hoc checks, and a process-scope-only
probe could falsely report settings that existed in `.env` as missing.

## Decision

Load and require all four authenticated role settings through the same bounded `.env` lookup used by
the six existing settings. Emit only each variable name with PRESENT/MISSING and two boolean markers
showing whether reference and candidate reader/administrator identities are distinct. Never emit,
hash, persist, or interpolate the credential values. Add a static disclosure-policy regression and
run it from the Phase 0 gate even when external connectivity is skipped.

## Consequences

One preflight now proves the ten required names, path access, distinct role identities, reference
reachability, and PostGIS reachability without disclosing configured values. Environments that do not
need authenticated live qualification must use a narrower diagnostic rather than treating an
incomplete release environment as ready.
