# ADR 0573: Bind the PostGIS launcher environment to the repository root

## Status

Accepted locally after exact-v0.1.3 OGC Attempt 42 stopped before Docker Compose.

## Context

Attempt 42 started exactly once from clean qualification revision
`c037e071a844db5463a22d3928c8f59b8510742e`. Runtime initialization, combined catalog admission,
full WFS applicability preparation, harness admission and byte-identical prebuilt candidate admission
all passed. The PostGIS launcher then looked for `.env` in the parent of the repository. The active
project contract stores `.env` at the repository root, and the parent file does not exist.

The compose invocation marker had already been written, but Compose itself was never called. Docker
therefore contains no Attempt 42 container or volume. Authenticated preflight and all official suites
remain unstarted.

## Decision

- Resolve the environment file directly under the calculated repository root.
- Keep the existing missing-variable and downstream path checks fail-closed.
- Add a static regression that requires the repository-root expression and rejects the former parent
  expression.
- Keep Attempt 42 immutable and non-resumable.
- Require separate approval for a new zero-state Attempt 43.

No environment value, credential or connection string is persisted in this decision or its evidence.
