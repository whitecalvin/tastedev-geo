# ADR 0159: Endurance workload accounting integrity

## Context

The endurance loop initialized the reference-failure flag before startup but not before every
request pair. After one real reference error, all later workload rows accumulated false errors even
though the aggregate counter increased only once. The contradictory checkpoint could not support
service-level endurance conclusions.

## Decision

Reset both side-specific failure flags for every pair. Before every atomic checkpoint and final
summary, require the sum of workload pair counts and each side's workload error counts to equal the
corresponding aggregate. Validate the same invariants before resuming a checkpoint, before starting
the candidate process.

Store latency samples in typed generic lists so append cost remains amortized O(1) throughout a
24-hour run. Before writing or resuming, additionally require exactly one latency sample per side
and pair, bounded sample counts, nonzero response-byte totals after the first pair, a positive
candidate process-start count, and workload error counts no greater than their pair counts.

Require a successful reference-server preflight immediately before sampling. Track consecutive
reference failures as checkpoint state and stop after a configurable bounded threshold (default
three), writing a consistent non-completed checkpoint before failing. Reject resume when the saved
threshold differs or the checkpoint already reached it.

The isolated instrumentation builds the candidate once before starting its local reference. Its
two nested endurance runs use the explicitly prebuilt binary, while normal endurance execution
continues to build current source itself. This ordering prevents Windows executable replacement
from racing the intentionally running local reference and does not weaken the production run's
current-source build boundary.

Invalidate and remove the affected checkpoint, stop only the owned parent and child processes,
remove its validated isolated temporary cache, and restart the uninterrupted 24-hour run from zero.
A corrected ten-second run must complete with exact pair and error sums before the long run starts.

## Consequences

Per-workload and aggregate errors can no longer silently diverge, and array-copy growth cannot turn
the sampler itself into an increasing endurance load. The prior 2,160-second run and the first
replacement run that still used array append are not evidence and must never be included in
acceptance. The final replacement run retains one process start, atomic checkpoints, non-secret
aggregates, and the existing `release_evidence=false` boundary.

A reference outage now consumes at most the configured consecutive failure budget instead of
silently spending hours producing unusable paired evidence.
