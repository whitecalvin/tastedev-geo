# ADR 0482: Keep candidate environment reset inside the release repository

## Context

The exact-main manual release workflow failed after its preceding security
cases passed because the OGC CITE console runner dot-sourced an environment
reset helper from the parent of the Rust repository. That parent exists in the
development layout but is not part of an isolated GitHub checkout. Local tests
therefore passed for the wrong filesystem reason while the hosted checkout
failed closed.

## Decision

The helper is a release-repository input and lives in `tools/` beside the
runner. The runner resolves it from `PSScriptRoot`; it never searches a parent
workspace. The execution-policy test requires the helper and the repository-
local import, then executes a behavioral probe proving that only environment
keys with the `GEOSERVER_RS_` prefix are removed and unrelated keys survive.

## Consequences

An isolated checkout now contains every script needed by the hosted security
matrix. A missing helper or a return to parent-workspace lookup fails before a
release run. The failed hosted run remains immutable evidence and is not
resumed or automatically rerun.
