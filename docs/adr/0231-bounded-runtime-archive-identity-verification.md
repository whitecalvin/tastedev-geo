# ADR 0231: Bounded runtime archive identity verification

## Status

Accepted and locally verified; hosted archive and attestation remain pending.

## Context

The hosted workflow retained a rehearsed Docker image archive and recorded both the archive SHA-256
and Docker image ID. Those values were structurally validated, but a consumer had no repository
tool proving that the downloaded archive bytes actually contained the config whose content digest
defines the recorded image ID. Loading an uninspected archive into a Docker daemon would also add an
unnecessary execution and state-change boundary to provenance verification.

## Decision

`tools/test-hosted-runtime-artifact.ps1` verifies the archive without extraction or Docker. It first
requires the exact-commit network-build evidence contract and the archive SHA-256. It then streams a
maximum 1 GiB tar with at most 10,000 bounded, unique, confined entry names. Only directory and
regular-file entries are allowed; links, devices, traversal, absolute paths, control characters,
duplicates, oversized manifest/config documents, and truncated entries fail closed.
Before semantic conversion, every archive JSON document is decoded as strict UTF-8 with a bounded
depth and recursively checked for duplicate object keys. This prevents last-key-wins parser behavior
from hiding conflicting config, manifest, descriptor, platform, identity, or runtime settings.
Security-relevant scalar fields also require their exact JSON type: schema versions and health timing
are integers, while platform, identity, paths, commands, and media types are strings. Required runtime
config properties must be present rather than being accepted through a missing-property/null default.
Because config, layer, and descriptor checks require several non-extracting passes, the verifier keeps
both the archive and exact evidence summary open under read-only sharing for the whole operation. It
records their initial length and SHA-256 and recomputes both immediately before success. Platforms
that enforce share-deny semantics block a concurrent writer; platforms that permit path replacement
still fail the final identity check. Every exception path releases both leases.
After the tar reader reaches its end marker, the verifier consumes the remaining bounded stream and
accepts only zero padding. A nonzero trailing payload therefore cannot be hidden behind an otherwise
valid archive even when a replacement evidence document records the mutated archive hash.

The Docker `manifest.json` must contain exactly one image, one to 256 unique existing layers, and an
existing config. Docker 25 and later store the compatibility config at a content-addressed
`blobs/sha256/<digest>` entry rather than a `.json` filename. The verifier therefore completes the
first full hashing pass, resolves the manifest reference, and performs a second non-extracting scan
that captures only that exact config under the 1 MiB ceiling. It hashes those bytes and requires
`sha256:<config hash>` to equal the recorded runtime image ID. The config must describe the same
number of rootfs diff IDs as the manifest and each uncompressed saved layer must hash to its ordered
diff ID. Its runtime config must also retain numeric `10001:10001`, the exact server entrypoint,
empty command/working directory, only port 8081, the binary healthcheck with fixed bounded timing,
the exact `linux/amd64` release platform, the pinned base image's exact non-secret standard `PATH`,
and the exact listen address. Both environment entries are mandatory and additional names or
values fail without being echoed. The verifier reports only entry and layer counts, never archive paths, digests, tags, config
content, or layer content.

The verifier also streams every ordered uncompressed layer as a nested tar without extraction. It
applies overlay whiteouts and opaque-directory resets affecting the server path, rejects non-directory
ancestors, duplicate binary operations, links, missing execute permission, empty/oversized payloads,
and more than 100,000 nested entries. The final active `/usr/local/bin/geoserver-rs` content SHA-256
must equal the build evidence binary digest. Thus the archive config, layer chain, and exact built
server are joined rather than merely coexisting in one summary.

Whiteout and opaque markers are accumulated per layer before updating the active lower-layer state.
Files added by that same layer are then applied after the reset, independent of tar entry order.
Consequently a trailing opaque marker removes inherited files but cannot erase a server or CA bundle
added earlier in the same tar. Direct target whiteout/add conflicts remain rejected as ambiguous
duplicate target operations.

Read and execute permission is evaluated against the configured numeric UID/GID `10001:10001`, not
against an aggregate "any execute bit" check. Owner, group, or other mode bits are selected from the
entry UID/GID exactly as the runtime kernel identity would select them. The CA bundle uses the same
calculation for read permission. This rejects a root-owned `0700` binary or `0600` trust bundle even
when the file payload itself is otherwise valid.

The same ordered overlay scan tracks `/etc/ssl/certs/ca-certificates.crt`. Parent and target
whiteouts, opaque-directory resets, and non-directory ancestors invalidate it. The final entry must
be a non-empty regular file no larger than 16 MiB and must contain both PEM certificate boundary
markers. Its payload SHA-256 must equal the schema 3 evidence digest captured from the pinned
builder before runtime assembly. This independently proves that the no-install runtime stage retained the exact plausibly formatted
trust bundle after all layers; it does not assert trust in every certificate in that bundle.

For a content-addressed archive, `oci-layout` and `index.json` are mandatory. The layout version,
single OCI image-manifest descriptor, descriptor digest and size, config descriptor, and every
ordered uncompressed layer descriptor must match both the archived blob bytes and the compatibility
manifest/config chain. A valid archive therefore cannot present one image through `manifest.json`
and a different image through its OCI index.

The self-test creates an isolated minimal Docker-25-style content-addressed save tar and requires
success, then proves rejection of archive digest drift, config/image identity drift, OCI/compatibility
config divergence, duplicate JSON keys, numeric type drift, verification-time archive/evidence mutation, platform/PATH drift, execution-identity and inherited-command drift, layer/diff-ID drift, server-binary and CA-bundle identity drift, missing/malformed/inaccessible CA bundles, an inaccessible server binary, a traversal entry, and evidence-rebound nonzero trailing
payload. Hosted CI runs the verifier before
preserving or attesting the archive. The security matrix tracks the verifier as an independent
automated supply-chain case.
The valid fixture also places a root opaque marker after the current-layer server and CA entries to
lock order-independent overlay behavior.

## Consequences

Downloaded runtime evidence can be bound to its exact archive and image configuration without
executing image content or mutating a container daemon. This verifies archive integrity and image
identity and the exact server payload selected by ordered layer semantics, not other layer semantic
safety, CA trust policy, registry manifest digest, signature trust, runtime behavior, or production rollback. Actual hosted evidence, attestation verification, final-image linkage review,
and registry digest signing remain release HOLD items.
