# ADR 0579: Admit the final seven-suite run only after complete live capability validation

## Status

Accepted locally.

## Context

Repeated official runs had been discovering fixture, orchestration and capability defects too late.
The final OGC run must instead be a confirmation of an already validated candidate. A complete live
preflight found that WFS 2.0.2 did not advertise `Transaction` in the combined catalog. Individual
catalog stores used the same PostGIS connection and schema, but assembly created one backend object
per store. The outer routed store therefore could not prove that all mutations shared one atomic
transaction boundary and correctly removed write capabilities.

The same preflight later found a checker error: WCS 1.0 uses the existing
`workspace__coverage` wire identifiers, not catalog `workspace:coverage` QNames.

## Decision

- Do not create numbered OGC executions for diagnosis. The next official execution is one final
  ordered seven-suite confirmation after all static and live admission checks pass.
- Group PostGIS vector stores only when their validated environment secret-reference name and native
  schema are identical. Connect the union of their relations once, route every public feature type
  through one backend, and insert the same routed-store `Arc` for each catalog store.
- Keep different secret references, schemas, file stores and external stores separate. If any grouped
  relation cannot be assembled, activate none of the group and report bounded store issues.
- Require live WMS, WFS, WMTS and WCS capability inventories, authentication, PostGIS feature access,
  lock/history binding and immutable inputs before TEAM Engine invocation.
- Build the final candidate once from an exact clean commit with a dedicated Cargo target, one build
  job, locked/offline dependency resolution and a fail-closed source/binary binding. The builder is
  separate from numbered attempts and cannot invoke TEAM Engine.
- Use the established WCS `workspace__coverage` identifier contract in the admission checker.
- A failed official confirmation is preserved and diagnosed offline; it never automatically creates
  another execution.

## Consequences

The complete current-source preflight passes all seven service/version observations with zero
official-suite invocations. Because the backend assembly changed, the Attempt 48 binary is invalid.
One clean source revision and a new source-bound optimized candidate are required before the final
preflight and separately authorized seven-suite confirmation. GitHub, signing, deployment and
Revision 4 remain outside this decision.
