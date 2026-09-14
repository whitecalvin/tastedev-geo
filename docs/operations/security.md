# Authentication and security boundary

The process starts default-deny. Anonymous read, static bearer, and local Basic profiles are
mutually exclusive. Partial or conflicting environment configuration aborts startup without
including values in the error.

The local profile requires exactly these variable names:

- `GEOSERVER_RS_BASIC_USER`: one bounded non-whitespace subject.
- `GEOSERVER_RS_BASIC_PASSWORD_HASH`: an Argon2id PHC string with version 19, at least 19,456 KiB
  memory, two iterations, one lane, and 32 output bytes.
- `GEOSERVER_RS_BASIC_ROLES`: unique comma-separated values from the closed set `reader` and
  `administrator`.

Generate the PHC hash in an approved offline credential tool and inject it through the platform
secret mechanism. Do not place a plaintext password or hash in source, shell history, image layers,
fixtures, logs, or documentation. Basic credentials are only base64 transport encoding, so this
profile requires end-to-end TLS or an authenticated TLS-terminating proxy on a trusted network.

The adapter rejects duplicate Authorization headers, invalid UTF-8/base64, missing separators,
oversized values, unknown users, and wrong passwords with the same non-disclosing authentication
error. Unknown subjects execute the same Argon2id verification class against a randomly salted
dummy hash before failing, reducing the direct user-enumeration timing signal. Store debug output
contains only the user count and never subjects or password hashes. Decoded credentials and
supplied passwords are zeroized on drop. Local Basic authentication
locks a subject for five minutes after five consecutive failures. Successful authentication and
lock expiry clear that subject's counter. Tracking is capped at 10,000 subjects and fails closed
when full; neither subject nor credential material is returned in the authentication error.
REST authorization evaluates the authenticator exactly once per request. Its non-secret outcome is
carried into the 401/403 response and audit event, so a failed Basic request increments the lockout
counter once and does not repeat Argon2 work during denial rendering.

This in-process lockout is not a distributed request-rate limiter and resets after restart.
Password changes currently require secret replacement and graceful process restart; OIDC, mTLS,
live rotation, proxy-aware distributed rate limiting, and durable audit export remain release-gate
work.

## Unsafe and native dependency boundary

`tools/test-unsafe-ffi-inventory.ps1` requires locked Cargo metadata to match the exact versioned
build-dependency, `custom-build` target, and `links` package inventories. It also verifies the SHA-256
of every `custom-build` entry source and its reviewed process/network/include lexical surface against
`docs/custom-build-source-inventory.json`; direct static Rust `include!` files and the recursively
resolved, package-confined static Rust module closure are separately hashed. Entry `#[path]`
overrides and direct network primitives across the entry/module closure are denied. An isolated
self-test requires a mutated module hash to fail.
The workspace `server` build target is also inventoried. It validates the fixed
66-file embedded GML/XLink schema tree, concatenates the bounded bytes into one
`OUT_DIR` blob and emits a deterministic path-to-offset table; the server source
contains the only static `include_bytes!` for that blob. The reviewed build
entry has no process, network, or executable include surface, and any entry-byte
change requires an explicit inventory digest update and review.
The tool requires every workspace crate/binary/fuzz root to compile with
`forbid(unsafe_code)`, and rejects direct unsafe blocks, unsafe functions/traits/implementations, or
native extern declarations in workspace crate and fuzz-target sources. The security matrix runs
this check in CI. It is a static Rust source-closure integrity and review-drift boundary, not a
completed semantic audit of invoked tools, transitive native source behavior, or the final binary; those remain
external release evidence.

`docs/native-source-inventory.json` additionally fixes the complete bounded native/build-support
file trees of all seven `links` packages by count, total bytes, and an ordinal package-relative tree
digest. `tools/test-unsafe-ffi-inventory.ps1` rejects reparse points, unsafe paths, source-class or
ceiling drift, and any file/tree change without printing paths, hashes, or content. Its self-test
also requires a changed native tree digest to fail. This is vendored-byte integrity evidence, not a
semantic source review or proof of the exact files consumed by invoked build tools.

`docs/build-helper-source-inventory.json` covers the 12 locked direct build-dependency packages with
a bounded ordinal Rust source-tree digest and exact process/network lexical file counts. The current
closure is 82 files, with 14 process-pattern files and one network-pattern file. Drift and a mutated
tree-hash self-test fail closed. A lexical match is not treated as an executed call; the hosted
release build must still run offline with Docker `--network none`. Hosted wrapper evidence now binds
explicitly routed common tools and generated `OUT_DIR` content, while independent semantic review
and kernel-complete process/input tracing remain pending.

The external semantic review is normalized with `native-ffi-audit-gate`. Schema 2 binds the exact
source, candidate image, `Cargo.lock`, unsafe/FFI inventory, and native-source inventory to SHA-256 identities for the auditor,
builder, signed audit statement, signature verifier, approved trust root, and four fixed observation
scopes: native dependency source, build scripts/tools, binary linkage, and decoder/database FFI. A
not-yet-verified signature is HOLD and a failed verification is FAIL. Run it only with an approved
external audit package:

```text
cargo run -p tastegeo-compat-tests --bin native-ffi-audit-gate -- --input <audit-input.json> --output <pass-report.json>
```

Exit 0 is PASS, 2 is a security regression, and 3 is incomplete evidence. The output path is created
only for PASS and is never overwritten. A locally synthesized input is not external evidence; the
auditor statement and signature must be retained and independently verified before using the report
as the `security-assurance/native-ffi-audit` component check.

Prepare the HOLD-safe external-auditor input only from an exact clean release source:

```powershell
tools/prepare-native-ffi-audit-input.ps1 `
  -ExpectedSourceCommit <40-lowercase-hex> `
  -CandidateImageDigest <sha256:64-lowercase-hex> `
  -ExpectedAuditorIdentityDigest <sha256:64-lowercase-hex> `
  -ExpectedAuditorTrustRootDigest <sha256:64-lowercase-hex> `
  -BuilderIdentityDigest <sha256:64-lowercase-hex> `
  -OutputPath <new-audit-input.json>
```

The tool hashes the three current source inputs, never fills audit observations or signatures, and
requires the generated document to exit 3/HOLD without a report. After the independent auditor
completes and verifies all fields, the release intake recomputes those same three digests; a
self-consistent report over different inventory bytes is rejected.

On Windows, run the inventory tool with `-VerifyReleaseBinary`. It first rebuilds the current server
with locked offline Cargo resolution, discards raw build output, and then compares the resulting PE
import table with the exact DLL allowlist. This validates only that Windows artifact and Cargo's
dependency-fetch boundary; independently retained build-script subprocess network isolation,
Linux/OCI linkage, and native dependency source review remain required.

Hosted CI additionally vendors the locked dependency graph before any build script runs, then uses
the digest-pinned Rust 1.88.0 image to execute an all-feature release build with Docker
`--network none`, read-only source, and Cargo `--locked --offline`. The same container wraps rustc
and a closed common native-tool set without retaining arguments, hashes bounded explicit regular-file
arguments before execution, then hashes normalized invocation records and the bounded generated `OUT_DIR` tree. Only a bounded commit/image/policy/exit/tool/input/
generated-output/binary-digest/ELF-`DT_NEEDED` JSON summary is retained; tool and shared-library names must be unique and
within the reviewed system-library allowlist. `tools/test-hosted-network-build-evidence.ps1` validates
that artifact fail-closed. `tools/test-hosted-build-trace-policy.ps1` pins prepare/build/summarize to
the same isolated container and its self-test rejects removal. The policy parser accepts only LF or
CRLF line endings around the required literal shell continuation and verifies both encodings in its
self-test, so Windows checkout conversion cannot skip or falsely fail the same fixed policy. This
wrapper scope is not a complete
kernel process trace and does not establish native-tool semantic safety. The verifier self-test and workflow definition are automated preflight;
the network-isolation claim requires a successful retained artifact for the exact release commit.
The same job retains the rehearsed runtime image archive. Before upload,
`tools/test-hosted-runtime-artifact.ps1` verifies the exact-commit archive SHA, bounded tar structure,
compatibility manifest/config identity, and OCI layout/index/manifest descriptor chain without
extraction or execution. Ordered nested layer/whiteout semantics must select an executable regular
server payload whose SHA-256 equals the build binary evidence and a bounded, non-empty regular CA
bundle with PEM certificate boundaries. Entry ownership and mode must grant the configured numeric
identity read access to both files and execute access to the server. The archived runtime config must also
preserve the exact Linux/AMD64 platform, numeric identity, exact entrypoint/healthcheck/port, and the
mandatory pinned standard PATH/listen-address values. Bytes after the tar terminator must be zero padding. Its
per-layer overlay evaluation applies whiteout resets to inherited state before same-layer additions,
independent of tar entry order. Its
strict UTF-8/depth/duplicate-key JSON preflight and
whole-verification archive/evidence leases with final length/SHA recheck prevent multi-pass TOCTOU.
Schema 3 also binds the bounded CA bundle copied from the pinned builder to the final ordered-layer
payload digest.
Its digest/config/OCI-divergence/layer/binary/CA-bundle/traversal/evidence-rebound trailing-payload self-test is an automated supply-chain case; actual hosted archive and
attestation verification remain release evidence.

For a local sanitizer rehearsal on Windows, install a nightly toolchain and cargo-fuzz, ensure the
LLVM x86-64 ASan runtime is installed, and run `tools/test-local-fuzz.ps1`. The tool executes all
three declared fuzz targets—geometry codecs, GeoTIFF open/decode, and the combined KVP/WFS/WCS
request plus CQL/Filter XML/SLD parser surface—with bounded time and isolated temporary corpus/artifact roots while
discarding raw compiler and runtime output. It is local preflight only; `FUZZ-002` still requires scheduled
hosted duration, coverage, crash triage, and retained non-secret campaign evidence.

After downloading the scheduled artifact, run
`tools/test-hosted-fuzz-evidence.ps1 -EvidenceDirectory <artifact-directory>`. It accepts exactly
the three declared summaries, positive coverage and executed-unit counts, the bounded campaign policy,
zero exits, and no crash artifact. `-SelfTest` proves valid acceptance and duplicate-key tamper
rejection without requiring hosted credentials.

The aggregate security matrix additionally accepts the production distributed PASS report and the
independent native/FFI PASS report as a paired external input. The strict intake command is
`tools/test-security-external-evidence.ps1`; it rechecks exact source/image binding, report shape,
the actual `Cargo.lock` plus both checked-in inventory byte digests, cardinality, audit independence,
signature state, scope coverage, and counters without logging any
opaque identity values. `tools/write-security-component-evidence.ps1` consumes those reports plus
the signed hosted fuzz directories only after the full release-mode matrix has zero pending cases.
It emits the fixed five-check security component but neither signs it nor changes hosted or
endurance execution state.

## Outbound HTTP and SSRF boundary

Outbound locations pass two independent allowlists before DNS resolution: the ordered catalog
URL-check rules and a closed canonical host/port policy. HTTPS is mandatory unless a deployment
explicitly constructs an HTTP-capable policy. User information, fragments, non-HTTP schemes,
trailing-dot host aliases, unapproved ports, and oversized locations fail closed. The URL-check
matcher sees both the supplied and canonical initial URL so normalization cannot silently widen a
rule.

The caller must resolve at most 16 addresses and validate the complete answer set. Empty,
duplicate, private, loopback, link-local, carrier-grade NAT, documentation, benchmarking,
multicast, reserved, IPv4-mapped, and conservatively classified special IPv6 answers are rejected.
The HTTP client must disable environment proxies and automatic redirects, then pin the connection
to one validated socket address while preserving the approved hostname for TLS. Every redirect is
limited, resolved again, checked against both policies, and prevented from downgrading HTTPS.

The remote COG reader already disables proxies and redirects, validates every DNS answer, pins the
connection, and uses the shared public-address classifier. External WMS/WFS transport must use the
full catalog-aware policy and repeat resolution after redirects before it can be considered
complete. The reusable `outbound-http` client now performs that lifecycle with bounded DNS/connect/
whole-request deadlines, identity encoding, strict response metadata, and a streamed body ceiling;
service-specific WMS/WFS capability parsing and catalog publication are still pending. The policy
and response types intentionally do not implement `Debug`; callers must preserve that
non-disclosure boundary.

## Browser and CORS boundary

The core profile is a non-browser administration API and emits no permissive CORS headers.
`POST`, `PUT`, `PATCH`, and `DELETE` under `/rest` or `/admin` are rejected when an `Origin` header
is present. They are also rejected when `Sec-Fetch-Site` reports `cross-site` or `same-site`.
Credentialed automation that does not run in a browser is unaffected. Public OWS POST requests are
outside this rule so browser map clients can continue to use them.

This deliberately disables browser-driven administrative writes, including same-origin writes
that carry `Origin`. A future management UI must add an explicit exact-origin allowlist and a
separate CSRF token design; wildcard or reflected credentialed CORS is not permitted.

## Request-rate boundary

The server applies a fixed one-second window of 120 requests to each resolved client IP. Direct
peer addresses are used unless forwarding metadata comes from explicitly trusted proxy networks.
At most 10,000 client windows are retained; expired windows are reclaimed, and a new client fails
closed when the bounded table remains full. Rejected requests receive 429 and a bounded
`Retry-After` value. Liveness and readiness probes are excluded so load cannot cause a false
orchestrator restart; all other HTTP surfaces share the limit.

The library exposes a validated `RequestRateLimit` override for deployments with measured traffic
profiles. This process-local fixed window is a resource-safety boundary, not a distributed DDoS
service. Multi-replica deployments still require a trusted edge limiter.
