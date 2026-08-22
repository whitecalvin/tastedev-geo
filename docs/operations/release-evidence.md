# Performance, endurance, and fault evidence

## Local current-worktree OCI diagnostic

`tools/test-local-oci-runtime.ps1` performs a real digest-pinned, locked, network-isolated release
build and runs the runtime-only image as non-root with a read-only root filesystem, no network,
all capabilities dropped, `no-new-privileges`, a bounded tmpfs, and a read-only empty data mount.
It requires health success, direct health execution, graceful SIGTERM exit zero, an archive digest,
and owned-container cleanup. Output must be a new directory below `target`.

The resulting `evidence.json` deliberately sets `release_eligible` to `false`: a dirty or otherwise
uncommitted local worktree cannot replace clean exact-commit hosted OCI, provenance, signature, and
independent verification evidence.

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
