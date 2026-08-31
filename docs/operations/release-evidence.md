# Performance, endurance, and fault evidence

The active first-release selector is `docs/native-release-profile.json`. Its Windows native gates
are required; production OCI and Kubernetes-specific gates are deferred to later deployment
profiles. The OCI procedures below remain valid for their original evidence identities but do not
block the native-first release. Native rollout, recovery, independent FFI review, and terminal
revision 4 remain required as described in `docs/operations/native-deployment.md`.

Every executable `tools/` reference in this runbook is carried in the independent Rust repository.
`tools/test-release-runbook-source-closure.ps1` derives and verifies that inventory, its required
helpers, and the repository-root path contract. Source closure makes the procedures executable from
a standalone checkout; it does not create or promote any release evidence.

## Local exact-source OCI diagnostic

`tools/test-local-oci-runtime.ps1` performs a real digest-pinned, locked, network-isolated release
build and runs the runtime-only image as non-root with a read-only root filesystem, no network,
all capabilities dropped, `no-new-privileges`, a bounded tmpfs, and a read-only empty data mount.
It requires health success, direct health execution, graceful SIGTERM exit zero, an archive digest,
and owned-container cleanup. Output must be a new directory below `target`.

Run it only from the exact clean source revision:

```powershell
tools/test-local-oci-runtime.ps1 `
  -ExpectedSourceCommit <40-lowercase-hex> `
  -OutputDirectory <new-directory-below-target>
```

Schema-2 `evidence.json` binds that revision to the exercised immutable Docker image ID and saved
archive digest without recording endpoints or credentials.

The resulting `evidence.json` deliberately sets `release_eligible` to `false`: even a clean local
exact-commit run cannot replace hosted OCI provenance, signature, and independent verification
evidence.

`tools/test-local-oci-production-mounts.ps1` accepts an already built runtime image and starts two
fresh restricted containers. It binds data read-only and cache/state as dedicated writable mounts,
applies CPU, memory, PID and init limits, performs authenticated core safe reads, publishes a
bounded GeoTIFF coverage and raster style through REST, and requires a real WMTS PNG to materialize
in the cache. The second container must recover the exact durable state and return byte-identical
tile/cache bytes without changing source data. The helper never prints its generated credentials.
Its result is also explicitly release-ineligible until repeated for the clean hosted artifact;
registry-backed mounts and immutable previous-image/state rollback remain separate evidence.

`tools/test-local-oci-image-state-rollback.ps1` takes distinct previous/current image tags, resolves
their immutable image IDs, and runs a previous/current/previous sequence against one bounded
read-only GeoTIFF data mount and matched writable cache/state mounts. It requires byte-identical
tile, cache, state, and source data plus health, restrictions, graceful stops, and cleanup across
all three instances. The result explicitly records `automatic_rollback=false` and
`release_eligible=false`; it proves local image/state compatibility, not a production controller
decision, registry signature, traffic rollback, or clean hosted source binding.

Use the bounded HTTP sampler only for credential-free safe GET endpoints. It records integer
latency samples, duration, declared concurrency, and error counts without storing URLs, headers,
or response bodies. `--concurrency` is bounded to 256 workers, cannot exceed the total request
count, and the output is rejected unless exactly the requested number of results was collected.

Run reference and candidate with the same request manifest, request count, concurrency, timeout,
response limit, host isolation, warm-up policy, and observation window. Redirect each JSON report
to a protected evidence directory; do not put endpoints on a shared command transcript.

`tools/test-performance-smoke.ps1` is a short local wiring check for concurrent reference and
candidate WMS GetMap, WFS GetFeature, WMTS GetTile, and WCS GetCoverage sampling. It requires zero
errors per workload and reports microsecond duration, bounded bytes, nearest-rank p50/p95/p99
latency and time-to-first-headers, request throughput and byte throughput.
It also records candidate readiness startup time and idle/end/peak RSS as local diagnostics; the
already-running reference process has no equivalent process-lifecycle observation in this runner.
Candidate process CPU time and logical-core-normalized utilization are recorded over the candidate
sample durations, but are not equivalent to isolated reference/candidate CPU measurements.
For the WMTS workload the runner uses an isolated temporary candidate cache and requires observable
miss, subsequent hit, one successful write, and zero cache errors. The cache path and key are not
stored, and the temporary directory is removed after the run.

`tools/test-reload-performance-smoke.ps1` measures candidate administrative reload separately. It
creates reader/admin credentials only in memory and the child environment, requires exact generation
progression and pre/post read continuity, and stores only microsecond timings and non-secret state.
It remains non-release evidence until production-scale, concurrent, reference-comparable SLO runs exist.
Its summary explicitly contains `release_evidence: false`; it must never be used to satisfy the
duration, workload diversity, RSS, or fault-injection release gates.

`tools/test-reload-under-load.ps1` overlaps bounded authenticated WMS GetMap workers with three
administrative reloads. Ephemeral reader/admin credentials remain in parent memory, thread-job
arguments, and the owned child environment only. The runner requires exact request cardinality,
zero read errors, exact generation progression, observed time-window overlap for every reload, and
post-load read continuity. Its non-secret summary sets `release_evidence: false`; this short,
single-service, single-process run does not satisfy mixed sustained load, reference, distributed,
production-catalog, watcher, connection-drain, or approved-SLO evidence.

`tools/test-process-restart-recovery.ps1` exercises a forced replacement of an isolated candidate
child owned by the runner. It observes process exit, measures stop-to-ready recovery in
microseconds, and requires byte-identical authenticated WMS capabilities before and after restart.
The ephemeral reader credential exists only in memory and the child environment. The summary omits
process identifiers, paths, endpoints, headers, bodies, and credentials and explicitly sets
`release_evidence: false`. This smoke does not replace graceful shutdown, concurrent endurance,
durable mutation, container/orchestrator, reference-parity, or broader fault evidence.

`tools/test-tile-cache-corruption-recovery.ps1` creates one entry in a validated temporary cache
outside the configured data directory, damages only that entry, and requires the live WMTS path to
regenerate an identical tile and subsequently hit it. It also requires zero cache errors and removes
the temporary root. Its path, key, payload, request URI, and configured paths are not serialized.
The summary sets `release_evidence: false`; single-entry local recovery does not satisfy concurrent,
distributed, quota, permission, disk, eviction, container, reference, or approved-SLO evidence.

`tools/test-durable-state-recovery.ps1` creates a primary/backup pair through authenticated REST
mutations, copies both opaque documents to a second temporary root, and starts an isolated candidate
from the restored pair. It then requires primary-only corruption to recover the older validated
catalog boundary and requires primary-plus-backup corruption to fail before readiness. Credentials,
paths, documents, catalog bodies, and endpoints are never serialized, and both temporary roots are
removed. The summary sets `release_evidence: false`; this does not replace protected cross-host
backup, database backup, concurrent drain, volume failure, image/state rollback, or approved RTO/RPO
evidence.

A schema 3 release evidence document must include representative reference and candidate workloads,
request count, duration, raw latency samples, error count, start/end RSS, and fault observations.
Fault scenarios include process restart, database interruption, network interruption, cache
corruption, and durable-state primary corruption. Each records recovery time, readiness, and data
integrity.

Evaluate evidence with `release-evidence-gate`. Exit `0` passes, `2` fails, and `3` means evidence
is incomplete. Minimum request/duration/fault coverage, p95/p99 limits, error rate, RSS growth,
recovery timeout, readiness, and integrity are fail-closed. Schema 2 additionally requires the
policy's minimum workload count, requires unique bounded workload IDs whose request/error totals
match the raw/aggregate cardinality, and rejects candidate process starts above the policy limit;
schema 1 is rejected rather than defaulted. Debug smoke samples and abbreviated runs are never
release evidence.

When `--output <new-report.json>` is supplied, only PASS creates the file. HOLD and FAIL leave it
absent, and an existing destination is never overwritten. The input must be a stable, non-empty,
non-symlink regular file of at most 128 MiB; this matches the final gate's raw structured-evidence
ceiling. `SUPPLY-014` and `SUPPLY-015` fix these persistence and intake boundaries.

The policy lists every required fault scenario by bounded non-secret ID. Fault evidence IDs are
unique and bounded; duplicates and malformed IDs are invalid. Healthy but missing required IDs HOLD,
while any observed recovery/readiness/integrity/timeout regression FAILS before completeness.

Schema 3 retains schema 2's paired measurements: it contains equal-cardinality raw reference and candidate latency
samples, independent errors, and equal per-workload request counts. The gate computes both p95/p99
sets and fails when candidate regression exceeds the approved integer-basis-point limits, even when
absolute candidate latency remains below its ceiling. This comparison does not waive controlled
resource, warm-up, ordering, concurrency, or reference resource-observation requirements.

Paired evidence also contains one time-to-first-byte sample per total-latency sample. TTFB must not
exceed its corresponding total latency. The gate applies approved absolute and reference-relative
p95/p99 TTFB limits. Each side additionally supplies a non-zero sampling duration and aggregate
response bytes. The report derives integer request-per-second milli-units and bytes per second and
fails if candidate request or byte throughput falls below the approved reference-relative
basis-point floor. Integer `u128` intermediates prevent overflow. These ratios are valid only when
the controlled host, request mix, concurrency, warm-up, and observation window are equivalent.

Release evidence records non-zero start, end, and OS-observed peak RSS for both processes. Each peak
must be at least its corresponding start and end value. The gate enforces an absolute candidate
peak ceiling, a reference-relative peak regression limit, and the existing candidate end-minus-start
growth ceiling. The report exposes aggregate byte counts and an integer basis-point ratio only.
Equivalent cgroup/job limits, process ownership, measurement window, and OS accounting are required;
candidate-only smoke RSS cannot be promoted into this paired field.

Both sides also provide positive process CPU time and logical processor count for the same sample
duration used by throughput evidence. CPU time cannot exceed wall duration multiplied by available
logical processors. The gate normalizes utilization to basis points, applies an absolute candidate
ceiling and a reference-relative regression ceiling, and reports aggregate utilization only.
Equivalent CPU quotas and process accounting are required; machine logical-core counts alone do not
prove equivalent effective CPU capacity.

Startup evidence is a positive, paired process-start-to-readiness duration. The gate applies an
absolute candidate ceiling and a reference-relative regression ceiling. Reload evidence contains
equal, non-empty, bounded raw duration vectors for reference and candidate; every sample is positive.
The gate computes paired p95/p99 and enforces absolute candidate and relative regression limits.
Both runs must use equivalent immutable state, catalog size, readiness definition, warm/cold policy,
and load conditions. Candidate-only reload smoke is not paired release evidence.

Database evidence contains equal, non-empty, bounded positive query-duration vectors for reference
and candidate, positive peak connection counts, and eligible/pushed filter counts for both sides.
The gate enforces candidate absolute and reference-relative query p95/p99, absolute and relative
peak connections, a minimum candidate pushdown ratio, and a maximum loss from the reference ratio.
Only counts and microseconds are serialized; SQL, bind values, relation names, endpoints, and
connection data are forbidden. Both runs must use the same database snapshot, server limits,
transaction isolation, cache state, and request/filter mix.

`tools/test-postgis-rehearsal.ps1` runs five isolated live database contracts using only read-only
queries, connection-local temporary tables, rollback-only work, transaction-scoped advisory locks,
and a cancellable statement. It separately attempts compatible spatial-relation discovery/read and
server route assembly. Raw Cargo output is captured and discarded; only fixed case IDs and counts
are emitted. A missing deployment relation yields HOLD, and `-RequireRelationEvidence` exits
non-zero unless both relation cases pass. This rehearsal never substitutes for production TLS,
pool/restart, backup, reference differential, or approved database performance evidence.

Tile-cache evidence uses equal lookup counts and requires each side's hit, miss, and error counts to
sum exactly to its lookups. Positive raw hit/miss latency vectors must match their outcome counts.
Successful writes are positive, write failures are counted separately, evictions cannot exceed
writes, and peak occupancy is positive. The gate
enforces hit/miss p95/p99 absolute and paired regression limits, cache error rate, candidate hit-ratio
floor and loss, write-attempt error rate, eviction/write ratio and increase, and absolute/relative peak occupancy. Cache roots,
keys, layers, entry digests, and payloads are forbidden. Both sides require the same warm-up,
lookup manifest, byte quota, eviction policy, storage class, and cache lifecycle.

`tools/test-tile-cache-eviction.ps1` discovers two valid distinct coordinates from candidate WMTS
capabilities, probes their in-memory payload and entry sizes in one isolated process, then starts a
clean process with a one-entry quota. The A/B/B/A sequence must preserve bytes, retain one entry,
and expose exact writes, hits, misses, evictions, zero errors, and bounded occupancy. Cache lookup
count differs from HTTP request count because every single-flight miss rechecks after acquiring the
flight lock. The summary records both counts and sets `release_evidence: false`; probe sizes, URIs,
paths, keys, and payloads are not serialized.

The same rehearsal then starts a clean process with aggregate quota equal to the payload ceiling, so
the entry header cannot fit. WMTS must return the stable non-disclosing `NoApplicableCode` response,
publish no partial entry, and increment exactly one write-error counter. Restarting the same empty
root with a sufficient quota must restore readiness, publish once, return byte-identical content,
and reset process-local write errors. This is local fault evidence, not a storage-device failure test.

A third isolated scenario places a regular-file obstruction at the opaque layer-directory location,
requires the same stable error with no partial tile and one write error, removes only the validated
temporary blocker, and recovers byte-identical content in the same process. The opaque directory
digest and blocker path remain memory-only. This validates transient path recovery but not operating-
system permission denial, a read-only mount, or device-full behavior. The Windows-only tile-cache
unit rehearsal separately applies an inheritable native write-deny ACL to an isolated temporary
root, requires fail-closed publication with one write error and no partial tile after ACL recovery,
then proves same-instance publication and checksum lookup. It suppresses the principal, command
output, and path. This does not prove a read-only mount, device-full behavior, or another platform.

Use `tools/test-endurance.ps1 -DurationSeconds 86400` for the checkpointed mixed-service observation
profile. It cycles WMS/WFS/WMTS/WCS safe reads against both servers, retains bounded raw latency
samples, per-workload pair/error counts, and candidate RSS, and atomically replaces a non-secret checkpoint. `-PauseAfterSeconds`
performs a clean checkpointed pause and `-ResumeFromCheckpoint` preserves prior samples while
incrementing `candidate_process_starts`; a resumed run is not uninterrupted-process evidence. The
tool always writes `release_evidence: false`; an approved policy and the separate required fault
evidence must be assembled and evaluated before release.

For an unattended local run, use `tools/start-endurance-background.ps1`. It launches the bounded
runner through an output-free hidden worker so a monitoring shell does not own its stream handles.
First validate the mechanism with a complete short duration and confirm that the worker survives
launcher exit, writes a completed zero-error summary, and then exits. The atomic checkpoint remains
the only monitoring interface. Detached local execution does not imply service-manager, reboot,
hosted, OCI, or distributed durability.

Every endurance checkpoint must satisfy exact per-workload-to-aggregate pair and reference/candidate
error sums. The runner checks these invariants before writing and before resuming. A checkpoint with
inconsistent counters is invalid rather than partially usable; restart an uninterrupted run from
zero after correcting the instrumentation.

Latency samples use amortized O(1) typed-list append. Each checkpoint also requires one sample per
side and pair, bounded sample counts, positive response-byte totals after the first pair, a positive
candidate process-start count, and per-workload errors no greater than workload pairs. Any violation
invalidates the complete run.

The runner preflights the reference server and defaults to a three-consecutive-reference-failure
ceiling. Reaching the ceiling writes a consistent incomplete checkpoint and aborts. Resume rejects
an outage-ending checkpoint or a changed ceiling; restore the reference service and start a new
uninterrupted evidence run from zero.

On the Windows endurance host, pass `-MinimumStartFreeMemoryMiB 16384` and
`-MinimumFreeMemoryMiB 4096` for a release-intent run. The runner measures physical free memory
before deleting or replacing any evidence and refuses to start a candidate below either applicable
minimum. Every checkpoint binds the fresh-start and runtime values, start/current/minimum
observations, and a runtime preservation boolean. A runtime breach writes an incomplete checkpoint
and fails closed; it cannot create a completed summary. Both defaults remain zero only for short
instrumentation that is explicitly not release evidence. Candidate stdout and stderr are drained
asynchronously into a null stream with bounded memory, and cleanup must observe the exact process
exit and the absence of its listener.

Use `tools/update-endurance-scheduled-task.ps1` without `-Apply` for a read-only contract audit. If
it reports `UPDATE_REQUIRED`, rerun it with `-Apply` in an interactive PowerShell session. For a
password-logon task, Windows displays a credential prompt for the existing task principal; do not
put the password on the command line. The updater preserves the single action/trigger and idle
state, rejects a future automatic trigger, and has no task-start operation. After it reports PASS,
independently confirm at least 16 GiB free memory and zero owned endurance processes before an
explicit fresh zero-state start.

For a 86,400-second run, the runner also requires the newest `final-*` raster-cache qualification
manifest. Before memory preflight or evidence cleanup it verifies the exact source HEAD, candidate
binary, ImageN patch contract, zero-error qualification counts, and the five preserved artifact
digests. Every checkpoint stores only the resulting path-free source binding and rehashes the
manifest, candidate binary, and artifacts. Any mutation fails the run before a completed summary
can be written. Use `tools/test-endurance-release-binding-preflight.ps1` to exercise this real
binding with an intentionally impossible memory threshold; the test must leave existing evidence
and candidate listeners unchanged.

The final report must identify the immutable source revision, toolchain, candidate image digest,
fixture manifest revision, policy revision, and SBOM digest without embedding secrets or endpoint
addresses. Schema 3 additionally requires hosted-build-attestation, controlled-measurement-
environment and distributed-run-manifest SHA-256 identities plus 2 through 256 independent nodes.

Schema 3 requires these values as validated provenance: source and fixture revisions use bounded
lowercase hex, candidate image and SBOM use exact `sha256:` digests, and toolchain/policy use bounded
non-URL identifiers. The gate report emits only a validation boolean, not the values. Signature and
attestation verification, cross-manifest source/image binding, and proof that the declared nodes and
resource controls are independent remain mandatory separate evidence. Schema 2 is rejected rather
than upgraded with inferred values.

The manual hosted workflow produces a precursor `distributed-runtime-evidence` artifact from two
separate matrix workers. Every node artifact is signed before aggregation; the aggregate requires
distinct opaque runner-instance and environment digests, a common workflow run/source/image/archive
identity, non-root/read-only/network-none runtime controls, and four successful safe reads. Its raw
evidence digest and binding fragment can be incorporated into the acceptance binding only after the
remaining production distributed controls are independently verified.

Collect production-equivalent edge, identity-provider, shared-state, failure-domain, partition,
and automatic rollback observations into the schema accepted by the dedicated gate, then run:

```text
cargo run --locked -p compat-tests --bin production-distributed-gate -- \
  --input <production-distributed.json> \
  --output <new-production-distributed-report.json>
```

The report is created only for `PASS`; undersampling exits as `HOLD`, while any bypass, control
error, integrity loss, recovery-ceiling breach, or non-automatic rollback exits as `FAIL`. Raw
endpoints and identities do not belong in this input. Sign and independently verify the passing
report before binding it as the final `distributed-runtime` component.

Start from `docs/production-distributed-input.template.json`. It uses schema 2 and contains only
safe placeholder digests, zero counters, explicit unobserved markers, `not_injected` recovery, and
`not_triggered` rollback. Running it unchanged must exit 3 (`HOLD`) and must not create the requested
output. Replace bindings with exact immutable artifact digests, then change an observation marker or
outcome only after the corresponding production check actually ran. Do not fill unobserved fields
with successful values, reduce policy minima, join partial runs, or reuse a report output path.

The following preflight is expected to return exit 3 and leave no report:

```text
cargo run --locked -p compat-tests --bin production-distributed-gate -- \
  --input docs/production-distributed-input.template.json \
  --output <new-hold-probe-path.json>
```

After the actual typed input passes, create the fixed component from the exact clean release source:

```powershell
tools/write-distributed-runtime-component-evidence.ps1 `
  -ExpectedSourceCommit <40-lowercase-hex> `
  -CandidateImageDigest <sha256:64-lowercase-hex> `
  -ProductionDistributedInputPath <production-distributed-input.json> `
  -OutputDirectory <new-component-directory>
```

The producer reruns the typed gate, rechecks immutable input/report/source bytes, and emits exactly
the five checks fixed by component policy. Those artifacts materialize the node/failure-domain
inventory, per-node safe-read/identity/edge counters, identity revocation, shared-state controls,
node-failure and partition recovery, and complete automatic rollback observation. The producer
compares every materialized detail back to the accepted typed input before publication. Its self-test is synthetic. Sign and independently verify
the actual PASS component before feeding it to security evidence or the immutable final bundle.

Before signing any final component, collect every required check artifact beneath a new dedicated
artifact root and run the fixed component policy gate:

```text
cargo run -p compat-tests --bin component-evidence-gate -- \
  --input <component-input.json> \
  --policy docs/release-component-policy.json \
  --artifact-root <component-check-artifacts> \
  --output <new-component-pass-report.json>
```

The input binds each check ID and decision to a portable relative path and SHA-256 digest. The
artifact root must contain exactly those files and their required parent directories. Missing,
extra, aliased, symlinked, reused, or mutated evidence fails closed. HOLD and FAIL are never written
to `--output`. The exact component/check sets are fixed in the executable and checked-in policy;
editing the JSON cannot weaken them. A component-specific producer report, including the production
distributed report above, is one check artifact and must be wrapped by this gate before signing.

After the resulting component `PASS` report has been signed as a blob, verify it and generate the
exact final component bindings with `tools/verify-sigstore-component.ps1`. The verifier independently
requires the fixed policy revision, checked-in policy byte digest, and exact check set before
cryptographic verification. Supply the certificate identity and
issuer only through `TASTEGEO_COMPONENT_CERTIFICATE_IDENTITY` and
`TASTEGEO_COMPONENT_OIDC_ISSUER`. The command requires the expected source/image and the current
acceptance-binding, release-policy, and release-evidence digests plus explicit evidence, bundle,
verifier, policy, and trust-root paths. It emits no identity or digest values and creates:

- `signature-verification-result.json`
- `component-fragment.json`

Both files, the original report, signature bundle, verifier executable, policy, and trust root must
be copied unchanged into the immutable artifact root and bound under their final logical IDs. Add
the exact `docs/release-component-policy.json` bytes once under the common
`component-evidence-policy` logical ID.

After all nine component fragments exist, prepare the exact immutable package with:

```text
cargo run -p compat-tests --bin assemble-final-acceptance-bundle -- \
  --manifest <assembly-manifest.json> \
  --source-root <bounded-staging-root> \
  --output <new-bundle-directory>
```

The schema 1 assembly manifest has two arrays. `component_fragments` contains exactly one `id` and
portable `relative_path` for each required component. `artifacts` maps every final logical artifact
ID to a distinct portable source path beneath the staging root. This includes the four common JSON
documents, SBOM and provenance inputs, hosted/measurement/distributed evidence, every independent
node environment, and the six artifact roles for each component. Logical IDs are the same IDs listed
below for `final-acceptance-gate`; they are derived again from the parsed binding and fragments, so
missing and extra declarations fail closed.

The assembler creates `<new-bundle-directory>/artifacts` with deterministic paths and writes
`<new-bundle-directory>/final-bundle.json`. It reparses the copied common documents, all nine
standard component reports, and structured signature results, rejects mutation and cross-binding, and requires the embedded aggregate evaluator
to reach `pass` both before and after copying. It removes its new output on failure. Its
success marker is `READY_FOR_FINAL_VERIFICATION`; this is not a release PASS. Run the independent
final gate with the generated JSON as `--input` and the generated `artifacts` directory as
`--artifact-root`.

The manual hosted fuzz job signs its three bounded campaign summaries only after every target has
a zero exit, nonzero coverage, and nonzero executed-unit count. Download the retained summaries and
attestation into separate directories and resolve `FUZZ-002` for the exact source revision with:

```text
./tools/test-security-matrix.ps1 `
  -HostedFuzzEvidenceDirectory <summaries> `
  -HostedFuzzAttestationDirectory <attestation> `
  -ExpectedSourceCommit <40-lowercase-hex-source>
```

All three inputs are required together. This validates bounded subject identity and exact bytes;
final assembly must additionally reverify the Sigstore certificate identity and transparency-log
binding before treating the component digest as immutable release evidence.

After external signature verification has produced the bounded manifest identities, validate their
source/image/node binding with:

```text
cargo run -p compat-tests --bin acceptance-binding-gate -- --input <binding.json> --output <report.json>
```

The input uses schema 1 and embeds the schema 3 provenance plus hosted, measurement, and distributed
manifest bindings. The report contains only validation state and node count. A successful report
does not replace signature, infrastructure-independence, or component release-gate verification.
The input must be a stable non-empty non-symlink regular file of at most 1 MiB. A successful report
uses create-new and file-sync semantics and cannot overwrite an earlier result; `SUPPLY-016` and
`SUPPLY-017` fix these boundaries.

Assemble final core-profile evidence only after all component verifiers have produced signed-result
digests. The required set is fixed in the evaluator: license review, OGC conformance, differential
compatibility, security, migration/backup/restore, OCI runtime, rollout, hosted build, and
distributed runtime. Run:

```text
cargo run -p compat-tests --bin final-acceptance-gate -- --input <final-bundle.json> --artifact-root <immutable-artifacts> --output <final-report.json>
```

The schema 4 input embeds the schema 3 release policy/evidence, the acceptance binding, the exact
component-evidence policy digest, and a logical-ID to relative-path artifact list. Previous schema
1–3 inputs are rejected. The gate
walks only non-symlink regular files below the
given root, streams at most 512 MiB per artifact into SHA-256, and requires the actual bytes to match
every SBOM/provenance/node/component/signature/signature-result/verifier/policy/trust-root digest.
Missing, extra,
duplicate, absolute, parent-traversing, empty, oversized, or digest-mismatched artifacts are invalid.
The output cannot overlap the immutable artifact root or input and reports only validation state and
count, not paths or digests.

Every component signature-result artifact is a bounded, deny-unknown-fields schema 1 JSON document.
It must report `verified=true` and exactly repeat the component ID, decision, source revision,
candidate image, evidence and detached-signature digests, plus verifier ID and verifier-binary,
policy, and trust-root digests. The gate hashes and parses that result from the same open file handle,
caps it at 1 MiB, and rejects any mismatch. This prevents a caller from pairing a declared PASS with
a verification result for different bytes, policy, trust root, build, or component.

The common `component-evidence-policy` artifact is also bounded and parsed from the bytes whose
digest appears in the bundle. The gate compares its exact nine component/check sets with the
compiled contract, then parses every signed component evidence artifact and requires its policy
digest, component/source/image/decision, check cardinality, check IDs, and distinct check digests to
match. A signature-result digest alone cannot hide an arbitrary or policy-spliced component report.

The artifact set also contains `release-policy`. Its digest is explicit in the bundle, and its
deny-unknown-fields JSON must be structurally identical to the `ReleaseEvidencePolicy` evaluated by
the gate. Hashing and parsing again use the same open handle and 1 MiB structured-artifact ceiling.
The bounded policy revision label therefore cannot be reused with silently relaxed thresholds.

The raw performance/endurance/fault input is likewise required as `release-evidence`, with an
explicit bundle digest and exact deny-unknown-fields structural equality to the data evaluated by
the gate. It is hashed and captured from one open handle with a 128 MiB ceiling. This prevents a
caller from reusing valid provenance manifests while replacing the measured samples in the bundle.

The complete `AcceptanceEvidenceBinding` is required as `acceptance-binding`; its digest is a
separate final-bundle field, and its parsed structure must exactly match the embedded binding. Each
component signature result repeats this digest plus the release-policy and release-evidence digests,
so all component decisions are tied to one common source/image/node, policy, and measurement bundle.

The final bundle input is limited to a stable, non-empty, non-symlink regular file of at most
192 MiB. If `--output` is supplied, the destination must not already exist and must be outside both
the input and immutable artifact root; the CLI uses create-new, complete-write, and durability-sync
semantics. The file is created only for an aggregate `PASS`; `HOLD` and `FAIL` are emitted to standard
output with their nonzero exit status and leave no report file. Choose a new output name for every
successful acceptance attempt.

Artifact path components and the output filename use a portable ASCII alphanumeric/`-_.` profile
with a 255-byte segment ceiling and reject Windows device basenames. The verifier canonicalizes the
artifact root before walking components, so alternate data streams, device names, ambiguous Unicode,
and a symlinked parent alias cannot change the confined evidence root.
Portable relative path identities are case-insensitively unique across all logical IDs. Store shared
verifier/policy/trust-root bytes in distinct files when multiple logical bindings require them; path
aliasing is rejected even when the byte digests are equal.

The verifier recursively inventories at most 4,096 entries and 32 path components beneath the
canonical root. Symlinks, special entries, invalid names, portable aliases, and any regular file not
present in the logical binding list invalidate the archive. Its directory set must also exactly
match the parent prefixes required by declared files; empty, unreferenced, or portable
file/directory-alias directories invalidate the archive. Package only the declared evidence set.
The inventory performs a second streaming SHA-256 pass and compares the exact path-to-digest map,
detecting artifacts changed after their initial validation and before report creation.

The bundle embeds the schema 3 release policy/evidence and the acceptance binding, so the
evaluator recomputes performance/endurance/fault status instead of trusting a detached report.
Exit 0/2/3 means pass/fail/hold. Missing or held components and incomplete release evidence HOLD;
any observed failure FAILS before completeness. Actual-byte and structured-result binding prevents
digest-only or detached-decision claims, but the cryptographic verifier must still produce the result
under the declared trust root and policy on independent infrastructure.
Generate the human final acceptance report only from an exit-0 aggregate plus those verifications.

Scheduled and manually dispatched CI runs execute the independent `fuzz/` workspace with a pinned
nightly and pinned `cargo-fuzz`. Geometry text/binary parsers and the GeoTIFF metadata decoder each
receive a bounded 120-second libFuzzer campaign with a 2 GiB RSS ceiling. Crashes and generated
artifacts fail the job; longer sanitizer campaigns remain required for final security acceptance.

## Hosted CI cost and execution policy

Automatic pull-request and `main` push events run only the bounded fast Rust/OGC gate. Feature-branch
pushes without a pull request allocate no hosted runner, and a newer commit cancels only the obsolete
run for the same pull request. The weekly schedule runs read-only dependency audits and unsigned fuzz
checks without OIDC permission.

The network-isolated build, restricted OCI runtime, OIDC signatures, signed component reports, and
hosted distributed nodes are release evidence and therefore run only from an explicitly authorized
`workflow_dispatch` on the exact `main` revision. Do not dispatch the full workflow merely to obtain
ordinary development feedback. Batch release changes, verify the local quality gate first, then run
the full hosted gate once. `tools/test-ci-cost-policy.ps1 -SelfTest` fails if event conditions drift
back toward automatic expensive execution. This scheduling policy changes cost and cardinality only;
it does not waive any release artifact or independent-verification requirement.

The hosted-build component producer materializes the complete accepted network build evidence in its
clean-build artifact and the complete 28-subject SBOM manifest in its provenance artifact, then
compares both nested documents exactly to the strict snapshots accepted by archive, subject-byte, and
Cosign verification. Aggregate digests still bind the runtime archive, bundle, workflow, and source;
the producer self-test additionally runs the actual generic component gate and independent
signature-input verifier over its four generated artifacts. It remains synthetic and does not replace
an authorized exact-main run.

Immediate verification of the newly issued SBOM bundle is bounded to three attempts separated by a
fixed five-second delay. Every attempt uses the same pinned Cosign executable, immutable manifest and
bundle bytes, certificate identity, issuer, and subject; the snapshots are rechecked afterward. Three
nonzero results fail closed. The retry neither regenerates a signature nor converts a failed historical
run into release evidence.

## External OGC CITE evidence

Copy `docs/ogc-cite-evidence.template.json` to a new operator-owned evidence directory. Run the
seven declared official suites—`ets-wms11`, `ets-wms13`, `ets-wfs10`, `ets-wfs11`, `ets-wfs20`,
`ets-wmts10`, and `ets-wcs10`—against one immutable candidate image and retain every raw TEAM Engine
XML response. Accepted formats are TestNG XML (`testng-results`), CTL XML
(`execution`), and EARL RDF/XML with one `cite:TestRun`. Do not place credentials, authorization
headers, or connection strings in the manifest.

`docs/ogc-cite-suite-policy.json` is the authoritative source pin set. Do not substitute a newer
TEAM Engine or ETS tag during evidence collection. The manifest and execution statement must retain
the SHA-256 of those exact policy bytes, and their TEAM Engine plus all seven suite versions and
commits must match the policy. A policy update is a source change and requires new external reports;
reports from the previous pin set cannot be spliced into the new source revision.

Schema 3 additionally requires the schema-2 `execution-statement.json`. The runner statement repeats
the exact source commit, candidate image digest, TEAM Engine version and source commit,
runner-environment digest, opaque runner identity digest, and all seven complete manifest report
records. Each record binds one service-level CITE case to one protocol version, exact official suite
ID, suite version and source commit. Sign those exact statement bytes,
preserve the detached signature, verify it independently under the approved runner trust root, and
record the statement/signature byte lengths and SHA-256 values plus `signature_verification`, opaque
verifier identity, and trust-root digest in `runner_attestation`. Runner and verifier identities must
be distinct. Older manifest/statement schemas and `not_verified` evidence are rejected.

The repository provides `.github/workflows/ogc-cite-independent-signer.yml` as a manual-only
GitHub OIDC signer. It never runs on push, pull request, or schedule. Place the completed, secret-free
statement at `external-evidence/ogc-cite/execution-statement.json` on a dedicated evidence branch and
push that branch without opening a pull request. Record its full lowercase commit ID and the exact
lowercase SHA-256 of the statement. In GitHub Actions, select **OGC CITE independent signer**, choose
the `main` workflow ref, enter those two values and the exact approval phrase
`SIGN-OGC-CITE-STATEMENT`, and dispatch it once. The protected `ogc-cite-independent-signer`
environment should require a reviewer who did not produce the runner statement.

The workflow validates the exact commit, digest, statement schema, complete seven-suite mapping,
suite-policy binding, bounded artifact records, and absence of HOLD placeholders before signing. Its
`ogc-cite-independent-signature` artifact contains the unchanged `execution-statement.json`, the
Cosign 3.0.6 `execution-statement.sigstore.json` bundle, and `verification-policy.json`. The policy
file supplies the exact certificate identity and OIDC issuer values for the two local
`TASTEGEO_OGC_CITE_*` environment variables without printing them to the workflow log. Download the
artifact to a new isolated directory and independently run pinned Cosign 3.0.6 plus the repository
verifier. The workflow's immediate verification is a producer-side integrity check and does not
replace that independent verification. Never dispatch it for a template, a HOLD statement, changed
bytes, or a statement containing credentials, authorization headers, endpoints, or connection
strings.

Replace every placeholder, record each raw report's relative path, byte length, and SHA-256, then run:

```powershell
tools/test-ogc-cite-evidence.ps1 `
  -ManifestPath <manifest.json> `
  -EvidenceRoot <evidence-directory> `
  -ExpectedSourceCommit <40-lowercase-hex> `
  -ExpectedImageDigest <sha256:64-lowercase-hex>
```

For the combined internal/external release gate, pass the same four arguments to
`tools/test-ogc-conformance-matrix.ps1 -RequireReleaseEvidence`. Missing, partial, cross-build,
tampered, skipped, warning, not-tested, or failed evidence is rejected. The checked-in template is
HOLD-safe and is not release evidence.

After that exact release-mode matrix passes, create the fixed five-check component input and PASS-only
report in a new output directory:

```powershell
tools/write-ogc-conformance-component-evidence.ps1 `
  -ExpectedSourceCommit <40-lowercase-hex> `
  -CandidateImageDigest <sha256:64-lowercase-hex> `
  -ExternalEvidenceManifest <manifest.json> `
  -ExternalEvidenceRoot <evidence-directory> `
  -OutputDirectory <new-component-directory>
```

The writer refuses a source mismatch or existing output and revalidates all internal and external
evidence. Each service artifact materializes the complete mapped internal matrix records and complete
sorted external manifest report array, together with matrix schema/profile/release marker and immutable
matrix/manifest digests. It also snapshots and embeds the full runner execution statement,
attestation record, and detached signature bytes in every external service artifact. The writer
compares those nested records exactly to the accepted snapshots before publication. Its self-test
sends the generated five-check report through the independent
component verifier's exact identity/check-set policy and proves a missing check is rejected. This is only an
offline interface regression: it does not create a signature, cryptographically verify a bundle, or
turn synthetic CITE data into release evidence. The actual report is not final evidence until it is
signed with `tools/create-and-verify-component-signature.ps1` in an authorized exact-main manual
workflow and then independently verified with `tools/verify-sigstore-component.ps1` under the common
acceptance binding. A future signing workflow run requires separate operator approval; do not reuse
or repeat an earlier exact-main run for a newly generated OGC report.

## Differential compatibility component evidence

The human known-differences document and `docs/known-differences-policy.json` are a paired contract.
Before a release qualification, run `tools/test-known-differences-policy.ps1
-RequireReleaseEvidence`. Pending entries, malformed or duplicate identities, expired approvals, or
resolved entries without their live matrix case fail closed.

PowerShell child scripts are judged by terminating-error success and their exact PASS marker, not by
an inherited `$LASTEXITCODE` value. Run the root matrix with `-SelfTest` to exercise the cold-process
case before a qualification. This check executes validate-only policy and assembler tests; it does
not make live requests or create release evidence.

For a new clean immutable release revision, and only when no endurance or competing live
qualification is active, run the complete differential component writer once:

```powershell
tools/test-release-environment-preflight.ps1 `
  -Profile differential `
  -CheckConnectivity

tools/write-differential-environment-identity.ps1 `
  -ExpectedSourceCommit <40-lowercase-hex> `
  -SourceRoot <exact-clean-source-root> `
  -OutputPath <new-environment-identity-manifest>

tools/write-differential-compatibility-component-evidence.ps1 `
  -ExpectedSourceCommit <40-lowercase-hex> `
  -CandidateImageDigest <sha256:64-lowercase-hex> `
  -EnvironmentIdentityManifestPath <new-environment-identity-manifest> `
  -CandidateBinaryPath <prebuilt-candidate-binary> `
  -ExpectedCandidateBinaryDigest <sha256:64-lowercase-hex> `
  -OutputDirectory <new-component-directory>
```

For the native Windows release, omit `-CandidateImageDigest` and add
`-NativeBinaryProfile`. The writer then uses `candidate_binary_digest` as the sole top-level
component identity. Supplying both identities, or selecting neither identity mode, fails closed.

For the ordered local seven-suite candidate set, pass the preserved isolated combined fixture with
`-CandidateDataDirectory`. This non-secret override applies only to the owned candidate process and
does not rewrite or duplicate the private environment file. Omitting it uses the configured
`GEOSERVER_DATA_DIR`; a changed shared catalog can legitimately change conditional CITE cardinality
and must not be accepted by relaxing the fixed profile totals.

Authenticated WFS 2.0 or WMTS candidate runs additionally require an explicit
`-CandidateAttemptDirectory` and an explicit environment file stored below that directory. The
data directory named by the file must exactly match `-CandidateDataDirectory`; history, cache and
state paths must be below the same attempt root, and the loopback PostGIS port must match the
attempt's bounded fresh-project/fresh-volume runtime metadata. This admission check happens before
any candidate or TEAM Engine process starts and intentionally rejects a shared project `.env` even
when a process-level database override is present.

The preflight must PASS in the same operator environment before the identity producer starts. It
reports missing or invalid inputs by variable name only, verifies the data directory, performs
bounded reference and direct PostGIS connectivity probes, and keeps the database connection string
out of child-process arguments. With `-CheckConnectivity`, both probes must return PASS. Reference
FAIL, PostGIS FAIL, and PostGIS TOOL_MISSING produce `RELEASE_ENVIRONMENT_PREFLIGHT=FAIL` and exit 4;
an input-only result cannot be mistaken for live connectivity. A preflight PASS is only a
qualification prerequisite and is not differential evidence.

The environment identity producer makes four bounded authenticated capabilities observations, two
bounded PostGIS schema/hits observations, and at least four runner/toolchain observations. It emits
only their aggregate digests, cardinalities, exact source binding, and explicit false
secret/endpoint-materialization flags; URLs, hosts, credentials, tokens, and connection strings are
never written. Before a request it accepts process, user, or machine settings and at most one bounded
regular environment file; a duplicate assignment fails by variable name. The component writer
strictly reparses and materializes that manifest instead of
accepting caller-invented opaque digests. It refuses a dirty or mismatched source and a missing,
changed, linked, oversized,
or digest-mismatched prebuilt candidate binary. It forces every nested capture to execute those same
verified bytes instead of rebuilding a debug binary. Before any live environment is set, it requires
a complete Windows PE header on Windows or ELF magic on Linux and rejects unsupported verifier hosts.
It then executes all 17 matrix cases and 76 requests,
separately requires at least one reference-backed PostGIS feature type with exact
status/media/result counts, and materializes exactly five fixed checks. The core artifact includes
the complete sorted matrix case contracts and per-case observed request cardinality; the cancellation
artifact repeats the exact DIFF-016 contract and observation; the policy artifact includes complete
approved, pending, and resolved records. The writer compares those nested details back to the
immutable accepted matrix, policy, and execution before publication. It persists neither raw runner
output nor environment values. Its self-test is synthetic and does not run live requests.

Sign the resulting PASS report and independently verify it under the same common acceptance binding.
Do not treat an earlier console PASS, a validate-only matrix run, or the self-test report as release
evidence.

Before signing, copy the complete generated package without changing its bytes to the fixed evidence
path below in a dedicated evidence commit:

```text
external-evidence/differential-compatibility/
  differential-compatibility-input.json
  differential-compatibility-report.json
  artifacts/
    same-identity.json
    postgis-results.json
    cancellation-timeout.json
    core-services.json
    known-differences.json
```

Validate the committed package locally with the exact report digest, source revision, and candidate
image digest before requesting a signing run:

```powershell
tools/test-differential-component-signing-input.ps1 `
  -ComponentDirectory external-evidence/differential-compatibility `
  -ExpectedReportSha256 <64-lowercase-hex-without-prefix> `
  -ExpectedSourceRevision <40-lowercase-hex> `
  -ExpectedCandidateImageDigest <sha256:64-lowercase-hex>
```

For a native component, replace the last argument with
`-ExpectedCandidateBinaryDigest <sha256:64-lowercase-hex>`. After separate approval, dispatch
**Native differential component independent signer** from exact `main` with the binary digest and
approval phrase `SIGN-NATIVE-DIFFERENTIAL-COMPONENT`. It is manual-only and distinct from the OCI
signer; do not dispatch both for the same native report.

After a separate operator approval, dispatch **Differential component independent signer** from
`main` with the full evidence commit, the same three identities, and the exact approval phrase
`SIGN-DIFFERENTIAL-COMPONENT`. The workflow reads only the fixed evidence path, uses a dedicated
protected environment, signs with pinned Cosign 3.0.6, and publishes
`differential-component-independent-signature`. Do not dispatch it more than once for the same report
digest. Download the result into a new isolated directory and cryptographically verify the report,
bundle, signer identity, issuer, copied component artifacts, and verification policy. The signer has
its own workflow identity; use the identity and issuer approved for that downloaded bundle when
running `tools/verify-sigstore-component.ps1`. The final structured verification result cannot be
created until the common acceptance-binding, release-policy, and release-evidence digests exist.
For native verification, pass `-ExpectedCandidateBinaryDigest` instead of
`-ExpectedCandidateImageDigest` to `tools/verify-sigstore-component.ps1`.

## Security component evidence

`DIST-001` and `FFI-001` are resolved only from the PASS-only reports emitted by
`production-distributed-gate` and `native-ffi-audit-gate`. Validate both reports against the same
release identity with:

```powershell
tools/test-security-external-evidence.ps1 `
  -ExpectedSourceCommit <40-lowercase-hex> `
  -ExpectedCandidateImageDigest <sha256:64-lowercase-hex> `
  -ProductionDistributedReportPath <distributed-pass-report.json> `
  -NativeFfiAuditReportPath <native-ffi-pass-report.json>
```

The verifier requires strict, bounded, non-linked reports, exact PASS decisions and identities,
exact current `Cargo.lock`, unsafe/FFI inventory and native-source inventory byte digests,
distributed cardinalities, four complete native/FFI scopes, an independently verified auditor
signature, and internally consistent aggregate counters. The two reports are an all-or-none input;
an automated inventory, a hosted two-node precursor, or a locally invented PASS document is not a
substitute for production observation and independent audit work.

After signed hosted fuzz evidence for the same source and both external reports exist, create the
security component from a clean immutable revision:

```powershell
tools/write-security-component-evidence.ps1 `
  -ExpectedSourceCommit <40-lowercase-hex> `
  -CandidateImageDigest <sha256:64-lowercase-hex> `
  -RunnerEnvironmentDigest <sha256:64-lowercase-hex> `
  -HostedFuzzEvidenceDirectory <fuzz-evidence-directory> `
  -HostedFuzzAttestationDirectory <fuzz-attestation-directory> `
  -ProductionDistributedReportPath <distributed-pass-report.json> `
  -NativeFfiAuditReportPath <native-ffi-pass-report.json> `
  -OutputDirectory <new-component-directory>
```

The writer reruns all 80 automated and three external cases, requires zero pending cases, snapshots
and rechecks every input, and materializes exactly the five security checks fixed by component
policy. The fixed artifacts include the complete sorted attack matrix and supply-chain subset, both
hosted fuzz file inventories, and the complete strict-validated production distributed and native/FFI
reports. The writer compares those nested details back to the accepted immutable snapshots before
publication. Opaque runner identities must not contain endpoints, credentials, tokens, or connection
strings. Its self-test exercises only synthetic interfaces. Sign and independently verify the actual
PASS report under the common acceptance binding; neither the self-test nor a console matrix PASS is
release evidence. This command does not dispatch GitHub Actions or start revision 4 endurance.

## HOLD-safe production input handoff

After an exact clean source revision and immutable candidate image digest exist, prepare the five
external observation forms in one new directory outside the Rust source tree:

```powershell
tools/prepare-production-release-inputs.ps1 `
  -ExpectedSourceCommit <40-lowercase-hex> `
  -CandidateImageDigest <sha256:64-lowercase-hex> `
  -OutputDirectory <new-external-handoff-directory>
```

The preparer binds the same source and image identities into the OGC CITE manifest and runner
statement, production distributed, OCI runtime, production rollout, and migration/recovery
templates. It rejects a dirty or mismatched source, output inside the source tree, and overwrite of
an existing handoff. Before publication it
runs the four typed gates and requires each template to remain HOLD without creating a report; it
also requires all seven OGC suite-report placeholders to remain empty and the unsigned runner-statement
template to match them exactly. The seventh file is a deterministic manifest of the six input and
supporting-file digests with `release_evidence=false` and every record state fixed to `hold`. This
handoff is an operator checklist, not PASS evidence, a signature result, an Action dispatch, or an
endurance-test trigger.

The final output path is checked before staging starts and must not name any existing file,
directory, or linked entry. Always select a different new path for another handoff; never retry by
pointing the command at a preserved handoff directory.

The preparer also invokes the independent integrity verifier before atomically publishing the
directory. To recheck a transferred handoff without exposing its bound identities, run:

```powershell
tools/test-production-release-handoff-integrity.ps1 `
  -HandoffDirectory <preserved-handoff-directory>
```

It requires strict duplicate-free UTF-8 JSON, the exact seven-file inventory, every recorded byte
digest and common release identity, HOLD/no-report typed-gate outcomes, empty OGC placeholders, and
exact manifest-to-runner-statement report binding, and unchanged bytes across verification. Preserve
this directory unchanged. Copy the six input/supporting files
to a separate observation workspace before recording actual measurements; editing the preserved
handoff correctly invalidates its manifest and is rejected. Completed observation inputs and raw OGC
reports must still pass their typed gates and component writers and are not promoted by this HOLD
verifier. The supply-chain self-test separately rejects an input-byte mutation, duplicate manifest
key, unexpected seventh file, and source-identity drift even when the attacker recomputes both the
input and manifest digests.

## Migration, backup, restore, and rollback evidence

Copy `docs/migration-recovery-input.template.json` outside the repository and replace its HOLD-safe
placeholders only with measurements from the intended release environment. Bind opaque SHA-256
identities rather than paths, endpoints, credentials, tokens, or connection strings. Run:

```text
cargo run -p compat-tests --bin migration-recovery-gate -- --input <input.json> --output <new-pass-report.json>
```

All four operations must cover the same positive item count with zero errors and preserved
integrity. Migration requires a read-only source and isolated target; restore and rollback must meet
RTO and observed data loss must meet RPO. Exit 0/2/3 means PASS/FAIL/HOLD. Only PASS creates a new
report. Local rehearsal summaries retain `release_evidence=false` and are not production evidence.

After the typed gate would PASS, run the component producer from the exact clean source revision:

```powershell
tools/write-migration-recovery-component-evidence.ps1 `
  -ExpectedSourceCommit <40-lowercase-hex> `
  -CandidateImageDigest <sha256:64-lowercase-hex> `
  -MigrationRecoveryInputPath <production-input.json> `
  -OutputDirectory <new-component-directory>
```

The producer reruns the typed gate, rechecks immutable input/report bytes and source cleanliness, and
emits exactly the five policy checks. Each artifact materializes the complete operation observation
including its digest, errors, integrity and duration, along with source read-only/isolated-target,
minimum cardinality and RTO/RPO policy values. The producer compares those details back to the typed
input before publication. Sign and independently verify the resulting PASS component;
the producer self-test is synthetic and cannot close the production gate.

## OCI runtime component evidence

Use `docs/oci-runtime-input.template.json` to record production-equivalent data/cache/state mount
observations for the exact hosted runtime archive. Controls use `preserved`, `violated`, or
`not_observed`; missing observation is never equivalent to success. Produce the fixed six-check
component from a clean revision with:

```powershell
tools/write-oci-runtime-component-evidence.ps1 `
  -ExpectedSourceCommit <40-lowercase-hex> `
  -CandidateImageDigest <sha256:64-lowercase-hex> `
  -RuntimeArchivePath <hosted-runtime.tar> `
  -HostedBuildEvidenceDirectory <hosted-build-evidence> `
  -ProductionRuntimeInputPath <production-oci-input.json> `
  -OutputDirectory <new-component-directory>
```

The producer revalidates the archive and complete hosted evidence tree, reruns the production gate,
and emits `immutable-image`, `non-root`, `read-only-root`, `network-isolation`,
`production-mounts`, and `health-termination`. Each fixed artifact materializes its accepted typed
observation: immutable/non-root/read-only/network/capability/no-new-privileges controls, complete
data/cache/state integrity and restart controls, health and termination result, and applicable
cardinality or duration policy. The producer compares the complete detail projection back to the
same typed input before publication. The local rehearsal's `release_evidence=false` summary and the
synthetic self-test cannot close this gate.

## Production rollout component evidence

Copy `docs/production-rollout-input.template.json` outside the repository and replace its HOLD-safe
placeholders with controlled production shadow, canary, and automatic rollback observations. Use
opaque SHA-256 identities for the deployment environment, traffic policy, trigger observation, and
state inventory; do not record endpoints, credentials, tokens, or connection strings. First run:

```text
cargo run -p compat-tests --bin production-rollout-gate -- --input <input.json> --output <new-pass-report.json>
```

Exit 0/2/3 means PASS/FAIL/HOLD. Only PASS creates a report. Both shadow and canary must meet their
sample and error policies. Rollback must be automatic, restore the bound previous immutable image
within the limit, preserve readiness and state, reproduce the exact state digest, and pass the
required post-rollback reads without errors.

From the exact clean release source, materialize the fixed four-check component with:

```powershell
tools/write-rollout-component-evidence.ps1 `
  -ExpectedSourceCommit <40-lowercase-hex> `
  -CandidateImageDigest <sha256:64-lowercase-hex> `
  -ProductionRolloutInputPath <production-rollout-input.json> `
  -OutputDirectory <new-component-directory>
```

The producer reruns the typed gate, rejects mutable or mismatched input/source, and emits exactly
`shadow`, `canary`, `automatic-rollback`, and `state-integrity`. The fixed artifacts materialize all
stage counters and observation digests, the complete rollback trigger/restored-image/recovery/
readiness/state/post-read record, both state digests, and applicable policy thresholds. The producer
compares those signed details back to the typed input before publication. Its synthetic self-test cannot close
the production gate. Sign and independently verify the actual PASS component under the common
acceptance binding before using it in the immutable final bundle.
