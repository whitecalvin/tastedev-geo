# ADR 0375: Bind structured component signature results

## Context

Final acceptance schema 2 recomputed every declared artifact digest, but the component decision and
signature-verification artifact remained semantically independent. Arbitrary bytes with the declared
digest could occupy the verification-result slot while the bundle separately claimed `pass`. The
detached signature bytes themselves were also not part of the required artifact set.

## Decision

Require final acceptance input schema 3. Each component adds a distinct detached-signature SHA-256
identity, and the CLI requires the corresponding regular-file artifact. Component evidence,
signature, and signature-result digests are unique across the complete component set.

Parse every signature-result artifact as deny-unknown-fields schema 1 JSON capped at 1 MiB. It must
set `verified` to true and exactly repeat the component ID and decision, source revision, candidate
image digest, evidence digest, detached-signature digest, verifier ID, verifier-binary digest,
verification-policy digest, and trust-root digest. Hashing and parsing use bytes captured from the
same open file handle. A missing, malformed, false, stale, cross-spliced, or mismatched result is
invalid before aggregate acceptance. Previous final acceptance schemas are rejected.

The schema also binds the complete embedded release policy to a `release-policy` artifact digest.
The CLI hashes and parses the bounded policy bytes from the same open file handle and requires exact
structural equality with the policy used to evaluate the measurements. A caller cannot retain an
approved policy revision label while weakening SLO thresholds or required fault scenarios inside the
final bundle.

Bind the raw `ReleaseEvidence` document the same way through a `release-evidence` artifact digest.
The CLI hashes and captures at most 128 MiB from the same open handle and requires exact structural
equality with the measurements passed to the evaluator. The larger ceiling accommodates bounded
uninterrupted-run sample arrays without permitting the general 512 MiB artifact ceiling to become an
in-memory JSON allocation. A provenance match alone cannot authorize substituted measurement data.

Bind the complete hosted-build, controlled-measurement, distributed-run, and independent-node
identity structure as an `acceptance-binding` artifact whose digest lives outside that structure in
the final bundle. Parse it with the 1 MiB structured-artifact ceiling and require exact equality.
Every component signature result must repeat the acceptance-binding, release-policy, and
release-evidence digests. This connects each independently verified component decision to the same
common manifests, approved thresholds, and raw measurements without a self-referential digest.

Treat the final bundle input itself as an untrusted artifact. It must be a non-symlink regular file,
non-empty and at most 192 MiB, with stable metadata and bounded same-handle reading. The optional
report output must not exist, must remain outside the input and immutable artifact root, and is
opened with create-new semantics before a full write and durability sync. Final verification cannot
exhaust memory through an unbounded input or overwrite an existing file or symlink target.

Canonicalize the artifact root once before traversal. Every relative artifact component and the
output filename must be UTF-8, 1–255 bytes, and contain only ASCII alphanumeric, dash, underscore,
or dot characters. Reject Windows device basenames (`CON`, `PRN`, `AUX`, `NUL`, `COM1`–`COM9`, and
`LPT1`–`LPT9`) case-insensitively. This excludes alternate data streams, device paths, separator
ambiguity, trailing-space normalization, and non-portable artifact names across verification hosts.
Normalize every validated relative path to lowercase ASCII components joined by `/` and require that
portable identity to be unique across the complete logical binding set. Evidence packages cannot
rely on case-sensitive aliases that collapse to one file on Windows.

Inventory the canonical artifact root recursively with a 4,096-entry and 32-component-depth ceiling.
Reject symlinks, special entries, invalid or non-portable names, and case-folded aliases anywhere in
the tree. The observed regular-file and directory portable identity sets must exactly equal the
declared binding paths and their required parent prefixes. Reject a declared path that is both a
file identity and a directory prefix. Unreferenced files, empty directories, and host-dependent
file/directory aliases cannot ride inside an otherwise valid final evidence archive.
The final inventory streams SHA-256 for every observed file again and compares the complete portable
path-to-digest map with the declarations. A file changed after its first semantic or digest check is
rejected before the report is created.

Create the optional persisted gate report only when the aggregate decision is `PASS`. `HOLD` and
`FAIL` remain visible on standard output and through exit status but cannot leave a file that might
be mistaken for final acceptance evidence.

## Consequences

A caller cannot obtain final PASS by hashing unrelated verification-result bytes or by attaching a
valid result for another component, signature, build, policy, verifier, or trust root. The gate still
does not implement a universal cryptographic verifier: the declared verifier must create the signed
result under the bound policy and trust root on independently controlled infrastructure. Actual
signed artifacts remain required, so the current release decision stays HOLD.

ADR 0387 supersedes the final input version with schema 4 so the component policy and standardized
signed reports are materialized and independently reparsed. The schema-3 decision remains the
historical signature-result boundary.
