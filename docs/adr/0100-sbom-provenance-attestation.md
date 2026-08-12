# ADR 0100: SBOM provenance attestation

## Status

Accepted as CI configuration; hosted-run verification remains pending.

## Context

CI generated and validated CycloneDX documents but uploaded them as unsigned artifacts. Pull
request workflows must remain unable to mint repository attestations, while trusted builds need a
verifiable identity binding for their supply-chain evidence.

## Decision

- Grant `id-token`, `attestations`, and `artifact-metadata` write permissions only to the
  supply-chain and network-isolated binary build jobs.
- Run attestation only for push events; pull requests keep the existing read-only behavior.
- Attest every validated CycloneDX JSON document using `actions/attest` pinned to the immutable
  v4.2.2 commit.
- Preserve and attest the exact server executable whose SHA-256 appears in the validated
  network-isolated build summary, using the same immutable action revision.
- Document `gh attestation verify --repo` as the consumer-side verification command.
- Do not mark the release provenance gate complete until a hosted trusted run produces an
  attestation and independent verification succeeds.

## Consequences

Generated SBOM artifacts and the network-isolated server executable acquire keyless repository
provenance without managing long-lived signing keys. Hosted attestation verification, a signed
release container, retention policy approval, and the unresolved project license remain separate
release gates.
