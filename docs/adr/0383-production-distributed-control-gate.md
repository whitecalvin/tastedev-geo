# ADR 0383: Production distributed controls require a dedicated fail-closed gate

## Status

Accepted.

## Context

The signed hosted two-node rehearsal proves that one immutable OCI archive starts under restricted
runtime controls on independent workers. It does not prove the behavior of a production edge,
identity provider, shared cache and lock state, failure domains, network partitions, or automatic
rollback. The final acceptance bundle already requires a `distributed-runtime` component, but no
executable contract distinguished those production observations from the hosted precursor.

## Decision

Add `production-distributed-gate`. Its schema binds observations to exact source, candidate image,
deployment manifest, identity policy, edge policy, and previous rollback image digests. It requires
2–256 distinct node and environment identities in at least two failure domains. Each node must
provide bounded safe-read, authorized/unauthorized identity, and edge-limit observations.

The gate also requires cross-node cache, lock, and audit consistency; injected node-failure and
network-partition recovery; identity revocation propagation; and automatic rollback to a distinct
immutable previous image with readiness and state integrity preserved. Policy minima cannot be
weakened below four safe reads, two checks per identity class, ten edge-limit checks per node, and
ten shared-state operations. Any observed bypass, error, integrity loss, manual/missing rollback,
or recovery-ceiling violation is `FAIL`; structurally valid but undersampled evidence is `HOLD`.

The CLI reads at most 1 MiB and persists a report only for `PASS`, using create-new and durable file
sync. The report repeats the exact source, candidate image, deployment manifest, identity policy,
edge policy, and previous rollback image digests so its signature cannot be spliced across
deployments. `HOLD` and `FAIL` remain visible on stdout with nonzero exits but cannot leave a report
that could be mistaken for release evidence.

Schema 2 distinguishes an unperformed observation from a performed control failure. Identity
revocation uses a three-state control outcome, while shared-state evidence carries an explicit
observation marker. Failure and partition recovery use `not_injected` with `not_observed` control
outcomes; rollback uses `not_triggered` with the same unobserved outcomes. Those combinations are
`HOLD` and cannot persist a report. They must also carry zero counters and cannot claim preserved
controls. Once a control is observed or injected, any bypass, failed recovery, violated control,
manual rollback, wrong restored image, or recovery ceiling breach remains `FAIL`. This prevents an
operator template from inventing successful observations merely to remain structurally valid.

## Consequences

- Hosted two-node evidence can no longer be substituted for production distributed controls.
- External infrastructure must emit bounded non-secret counters and digests; endpoints, tokens,
  host names, and raw identities are neither required nor accepted by the report.
- `docs/production-distributed-input.template.json` is intentionally incomplete and deterministically
  returns `HOLD`; operators replace its placeholder bindings and observation fields as real checks
  are performed rather than changing the policy minima.
- A passing report must still be signed, independently verified, and bound as the
  `distributed-runtime` component of the immutable final acceptance bundle.
