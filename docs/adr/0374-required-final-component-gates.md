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
`Pass`. The original schema 2 CLI returns exit 0/2/3 for pass/fail/hold and rejects previous, missing, or
duplicate schema markers.

The CLI also requires an artifact root and one relative-path binding for every logical digest in
the bundle: SBOM and provenance manifests, hosted/measurement/distributed evidence, every node
environment, and every component evidence, signature result, verifier binary, policy, and trust
root. It rejects absolute/parent paths, symlinks in every path component, directories, empty files,
files over 512 MiB, missing/extra/duplicate IDs, and byte digests that differ from the bundle. The
artifact root and input cannot be overwritten by the output report. The schema 2 report exposes
only `artifacts_validated` and the bounded count, never local paths or digest values.

ADR 0375 supersedes the final CLI input with schema 3 by adding detached signature bytes and a
structured signature-result binding. Schema 2 remains documented here as historical behavior and is
now rejected rather than inferred or upgraded.

## Consequences

Final acceptance cannot be declared by selecting an easier subset or by attaching a report from a
different build. The evaluator returns aggregate counts and reasons only, never revisions, digests,
node IDs, endpoints, paths, or credentials. It now recomputes every declared evidence identity from
the actual bounded regular-file bytes, but it does not itself perform cryptographic signature trust
or infrastructure-independence verification. Until every actual component artifact exists and
passes, the project remains HOLD.
