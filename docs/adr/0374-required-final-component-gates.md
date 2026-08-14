# ADR 0374: Final acceptance requires the complete component-gate set

## Context

Performance/recovery evaluation and cross-manifest binding do not by themselves prove OGC,
differential, security, migration, OCI, rollout, licensing, hosted-build, and distributed-runtime
acceptance. A caller-controlled list could omit a difficult gate and still appear complete.

## Decision

Embed the core-profile required component IDs in the final evaluator: license review, OGC
conformance, differential compatibility, security, migration/backup/restore, OCI runtime, rollout,
hosted build, and distributed runtime. Each component must repeat the bound source revision and
candidate image digest and provide distinct `sha256:` evidence and signature-verification digests.
Unknown IDs, duplicates, malformed identities, cross-spliced source/image values, and reused
evidence or verification digests are invalid.
Each component also binds a bounded verifier ID and `sha256:` identities for the verifier binary,
verification policy, and trust root. These identify the verification mechanism without serializing
certificate subjects, repository URLs, host paths, or credentials.

Evaluate the full schema 3 performance/endurance/fault evidence inside the final bundle rather than
trusting a detached report. Any component or release-evidence failure yields `Fail` even if other
evidence is incomplete. Missing or held components and incomplete release evidence yield `Hold`.
Only a passing release evaluator, valid acceptance binding, and all nine passing components yield
`Pass`. The schema 1 CLI returns exit 0/2/3 for pass/fail/hold and rejects previous, missing, or
duplicate schema markers.

## Consequences

Final acceptance cannot be declared by selecting an easier subset or by attaching a report from a
different build. The evaluator returns aggregate counts and reasons only, never revisions, digests,
node IDs, endpoints, paths, or credentials. It validates identities and signed-verifier result
digests but does not itself perform signature trust or infrastructure-independence verification.
Until every actual component artifact exists and passes, the project remains HOLD.
