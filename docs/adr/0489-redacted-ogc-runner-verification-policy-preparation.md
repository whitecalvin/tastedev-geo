# ADR 0489: Redacted OGC runner verification-policy preparation

## Status

Accepted.

## Decision

The runner certificate identity and OIDC issuer must never be copied into an evidence file or typed
into a JSON policy by an operator. `prepare-ogc-cite-runner-verification-policy.ps1` reads both only
from the process environment, verifies the supplied executable reports Cosign 3.0.6, snapshots that
executable and the approved trusted root, and emits one create-new policy directory.

The policy contains only the verifier ID and SHA-256 digests of the verifier bytes, trusted-root
bytes, certificate identity text and issuer text. The producer reparses and verifies its persisted
policy, explicitly rejects raw identity materialization, rechecks external snapshots, refuses
overwrite and publishes through one directory rename. Missing identity variables are reported by
name only.

## Consequences

The operator no longer needs to calculate or transcribe identity hashes manually. This tool does not
select an identity or trust root, sign a statement, or promote evidence. Those approved external
inputs remain required for the OGC release gate.
