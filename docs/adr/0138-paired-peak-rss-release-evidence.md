# ADR 0138: Release evidence pairs peak RSS

## Context

Candidate-only end-minus-start RSS growth cannot establish memory efficiency relative to the
reference. It also misses a transient peak that returns to the starting level before the final
sample.

## Decision

Require non-zero start, end, and OS-observed peak RSS for reference and candidate. Reject evidence
unless each peak is at least its process start and end. Enforce a policy-controlled absolute
candidate peak ceiling, candidate/reference peak regression ceiling in integer basis points, and
the existing candidate end-minus-start growth ceiling. Use overflow-safe integer arithmetic and
report only aggregate byte counts and ratios.

## Consequences

Release evidence assemblers must own or otherwise reliably identify both processes and measure the
same workload window. Existing candidate-only smoke and checkpoint artifacts remain diagnostics and
cannot populate paired values. Equivalent host or cgroup/job limits, OS accounting, warm-up,
concurrency, and approved memory SLOs remain external requirements, so the performance gate stays
HOLD until those runs exist.
