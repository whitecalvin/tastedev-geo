# Shadow, canary, and rollback runbook

## Scope

Shadow only authenticated or public requests that are known to be safe and read-only. Never duplicate REST writes, WFS Transaction/LockFeature/ReleaseLock, administrative reloads, or requests carrying credentials that the shadow path is not explicitly authorized to receive. Observation records contain booleans and aggregate outcomes only; do not include URLs, headers, query values, feature payloads, subjects, tokens, or connection information.

## Gate input

Create a schema-version 1 JSON document containing `stage`, `policy`, and `observations`. Policy mismatch and candidate-error limits are integer basis points from 0 through 10000. Each observation uses explicit `scope`, `compatibility`, `candidate`, and `security` enum values. Generate compatibility outcomes with the existing capture and semantic differential tools.

Run the deterministic gate:

```text
cargo run --locked -p tastegeo-compat-tests --bin rollout-gate -- --input <observation-file> --output <decision-file>
```

Exit code 0 means `advance`, 2 means `rollback`, and 3 means `hold`. Invalid schemas or policies fail without a rollout decision. The report contains only counts, a stable reason code, stage, and action.

## State transitions

- Shadow remains hold until the minimum safe-read sample count is reached. Any unsafe-scope or security regression immediately requests rollback even before the minimum.
- Candidate error or semantic mismatch fractions above policy request rollback. Thresholds are not relaxed after a failure; classify and fix the implementation or approve a documented compatibility difference.
- A passing shadow gate may advance to a small canary. A passing canary gate may advance only to the next pre-approved traffic percentage, never directly to full traffic unless that exact transition was approved.
- Full stage remains hold/stable; it does not automatically declare final acceptance.

## Automatic rollback integration

The deployment controller, not this repository tool, owns traffic mutation. Configure it to consume only a signed/controlled decision artifact, map exit code 2 to the previously verified immutable image/configuration revision, remove candidate readiness, stop new candidate traffic, and wait for graceful drain. Re-run read-only health and compatibility probes after rollback.

This local gate proves deterministic decision semantics but does not prove a real load balancer, orchestrator, immutable image, or external database rollback. Record an environment-specific rehearsal before marking the Phase 8 rollout gate complete.
