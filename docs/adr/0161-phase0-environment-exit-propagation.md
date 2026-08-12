# ADR 0161: Phase 0 propagates environment gate failures

## Context

The Phase 0 driver invoked the environment checker but did not inspect its process exit code.
PowerShell continued after the checker returned exit 2, ran all code tests, and printed
`PHASE0_GATE=PASS` even when the reference endpoint was unreachable. The test results were valid,
but the aggregate environment-inclusive claim was false.

## Decision

After invoking the environment checker, require an exact zero exit code before generating inventory
or running fixtures and Rust checks. A nonzero environment result throws a non-secret Phase 0
classification and cannot emit the pass marker. Retain the explicit `-SkipEnvironment` mode for
isolating code, fixture, and contract regressions; its result must be described as code-only.

Use an explicit HTTP client with a three-second connect timeout and five-second total timeout for
the reference probe. Do not rely on the platform-dependent `Invoke-WebRequest` timeout, which was
observed to exceed its requested ceiling during the outage.

## Consequences

External reference, PostGIS, required variable, and path failures now fail closed at the aggregate
gate. During the current reference outage, normal Phase 0 correctly exits nonzero without a pass
marker, while the environment-skipped code gate remains green. Release evidence cannot confuse the
latter with a prepared external environment.
