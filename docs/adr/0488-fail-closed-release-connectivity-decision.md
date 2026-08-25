# ADR 0488: Release connectivity qualification fails closed

## Context

The release environment preflight reported the reference and PostGIS probe outcomes separately, but
always emitted its final PASS marker after those observations. When no supported PostGIS SQL client
was available, the probe correctly reported TOOL_MISSING while the aggregate command incorrectly
reported PASS. That could allow a structurally valid environment to be mistaken for a connected
qualification environment.

## Decision

Accept connectivity qualification only when both the bounded reference probe and direct PostGIS SQL
probe report PASS. Any FAIL or TOOL_MISSING result emits the aggregate FAIL marker and exits with code
4. Keep the individual outcomes value-free, and retain the existing child-only database credential
boundary. Add a decision self-test covering PASS/PASS, reference failure, PostGIS failure, and missing
tool cases; bind its marker and the hard-failure branch into the policy test.

## Consequences

Input shape, path access, or reference reachability can no longer promote an incomplete connectivity
check. The current operator environment passes all 12 input checks and the reference probe, but the
aggregate gate remains HOLD because no supported PostGIS SQL probe executable is available. This is
missing connectivity evidence, not a database failure or parity result.
