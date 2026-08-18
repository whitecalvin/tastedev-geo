# ADR 0381: Signed hosted two-node runtime evidence

## Status

Accepted as the hosted independent-node execution contract. Production distributed admission,
identity-provider, shared-state, and rollback evidence remain separate release gates.

## Context

The release binding requires at least two independent node identities tied to one source revision
and one candidate image. A single OCI rehearsal proves image controls but cannot demonstrate that
the saved artifact starts and serves safe reads on separate hosted workers. Logical matrix labels
alone are insufficient because duplicated evidence or one runner replayed twice could satisfy a
cardinality-only check.

## Decision

Manual main-branch CI downloads the already verified runtime archive into two separate hosted
matrix jobs. Each job verifies the archive against the network-isolated build evidence, loads the
same image digest, and starts it as numeric non-root with a read-only filesystem, no network,
dropped capabilities, and no-new-privileges. A restricted helper joins only that container network
namespace and executes readiness plus WMS, WFS, and WMTS read requests.

Each node records only bounded identifiers and digests. The raw hosted runner name and tracking ID
are hashed in memory and are never written to artifacts. Node evidence is individually signed with
the pinned Cosign workflow identity. An aggregate job verifies both signatures, requires distinct
runner-instance and environment digests, and requires identical workflow run, source, image, and
archive identities. It emits a raw distributed evidence document and a release-binding fragment,
then signs both. Both JSON outputs use UTF-8 without a byte-order mark and explicit LF line endings
so an independent Windows or Linux verifier can reproduce their bytes exactly.

## Consequences

- A manual workflow produces cryptographically bound evidence for two independent hosted OCI
  executions from the exact saved artifact.
- Replayed node evidence, duplicated runner identity, cross-run splicing, source/image/archive
  drift, missing runtime controls, or fewer than four safe reads fail closed.
- Host-dependent newline conversion cannot change the aggregate digest; the self-test rejects CR
  bytes or a missing final LF.
- This does not prove multi-replica edge rate limiting, shared lock/cache behavior, external
  identity-provider enforcement, production registry mounts, network partitions, or production
  rollback. Those gates remain HOLD until their own external evidence exists.
