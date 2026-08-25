# ADR 0485: Own the restricted OCI lifecycle for OGC CITE

## Status

Accepted as local release-image qualification tooling. Produced suite output remains unsigned and
release-ineligible until the external runner and component signature contracts are satisfied.

## Context

ADR 0484 permits the console to target a numeric loopback Candidate but deliberately does not prove
what serves that endpoint. A caller-provided URL or image digest is not sufficient evidence that the
official suites exercised the retained exact-main OCI archive. The runner also must not disclose the
PostGIS connection string while adapting a host fixture endpoint for a container.

## Decision

`run-ogc-cite-oci-candidate-set.ps1` owns one complete local lifecycle:

1. verify the exact clean tracked source, bounded runtime archive, hosted network-build evidence,
   archive digest, source revision and image ID;
2. repeat the repository hosted-runtime artifact verifier before Docker mutation;
3. resolve and hash-check the archive's single OCI index descriptor and manifest, require that the
   manifest config digest equals hosted evidence, and load the retained archive only when that exact
   manifest descriptor is unavailable;
4. start one uniquely named container as user `10001:10001`, read-only root, `ALL` capabilities
   dropped, no-new-privileges, no restart, bounded `/tmp`, read-only `/data`, and one numeric-loopback
   published port, with anonymous read explicitly enabled only for the isolated qualification
   lifecycle;
5. pass the PostGIS value only through a non-shell process argument after replacing an original local
   fixture host with `host.docker.internal`;
6. require health readiness and invoke the exact ordered candidate-set runner in external mode;
7. verify the schema-2 candidate-set manifest binds source, image, archive, runtime identity and all
   seven suites; and
8. remove the owned container in `finally` on success or failure.

The candidate-set runner independently inspects the live container before validation, after every
suite and before publication. It requires the exact runtime manifest descriptor while separately
recording the hosted-evidence config digest, running state, fixed user, read-only root,
capability drop, no-new-privileges, bounded tmpfs, read-only data mount, no restart and an exact
loopback `8081/tcp` binding. Only SHA-256 of the container ID is materialized.

Candidate source and runner source are separate explicit 40-hex identities. Hosted build evidence
binds the former; the clean tracked verification worktree binds the latter. Both are materialized in
success and failure checkpoints, preventing a newer independent verifier from being relabeled as the
Candidate build or an older Candidate image from being relabeled as the runner source.

Apply mode is explicit. Without `-Apply`, the runner performs source, archive, evidence, environment,
runtime-verifier and create-new output preflight without starting or loading a container.

## Verification

Failure-first policy checks rejected the missing OCI runner and missing external runtime identity.
Self-tests now reject remote PostGIS rewriting and writable-root synthetic container identity. The
console, candidate-set and OCI wrapper policies pass with PowerShell parse errors zero.
The first real validate-only call exposed a strict-mode verifier bug for Docker configs that omit
`Cmd`, even though absent, null and empty are all valid no-command encodings. A property-existence
guard and a real absent-`Cmd` archive self-test now pass both strict nested and standalone validation.

The first apply call then failed before candidate creation because Docker Desktop's containerd image
store exposes the OCI manifest descriptor as `docker image inspect .Id`, while hosted evidence binds
the image config digest referenced by that manifest. Treating those distinct digests as one made an
otherwise valid retained archive unreachable. The replacement contract does not trust a mutable tag:
it hashes the descriptor blob from the retained archive, verifies that its config points to hosted
evidence, addresses Docker by the descriptor digest, and requires the live container's image identity
to remain that descriptor throughout all suites. Synthetic tests reject a descriptor mismatch.

The first descriptor-correct retry reached WMS 1.1 but preserved a zero-prefix failure checkpoint:
the immutable server retained its default-deny policy because the OCI wrapper omitted the anonymous
read setting that the owned-binary CITE launcher already applies. A no-suite diagnostic reproduced a
denied Capabilities request. The OCI lifecycle now passes the same explicit anonymous-read setting;
it does not add bearer credentials to suite artifacts or weaken the shared server.

## Consequences

This enables one honest local official-suite execution against the retained OCI image. It does not
produce an approved runner signature, cryptographic component signature, production distributed or
rollout evidence, or revision-4 endurance evidence. The output remains create-new and
`release_eligible=false` until those separate gates pass.
