# ADR 0450: Prepare official OGC CITE sources by exact commit

- Status: accepted
- Date: 2026-08-23

## Context

The checked-in suite policy pins TEAM Engine and seven ETS repositories, but a policy alone does not
produce an auditable runner source tree. A later build must not depend on a moving branch, an
unbounded checkout, a linked tree entry, or a partially published directory. The first Windows
prototype also showed that cleanup of read-only Git objects could mask the original operation error
and that TEAM Engine checkout requires repository-local long-path support.

## Decision

Add `tools/prepare-ogc-cite-runner-sources.ps1`. It strictly reads the checked-in policy, initializes
eight isolated repositories, fetches only each exact 40-hex commit, and verifies detached HEAD,
tree identity, clean state, bounded tracked-file cardinality, and safe regular paths. Symlinks,
submodules, absolute or parent-traversing paths, control characters, duplicate entries, and excessive
paths fail closed. On Windows, enable `core.longpaths` only in each prepared repository.

Publish with a new staging child beneath `rust/.runtime` and an atomic directory move. The final
target must be a new safe child. Cleanup validates the exact owned staging name and parent, rejects
reparse points, clears read-only file attributes, and preserves the original operation error if
cleanup itself fails. The manifest contains policy digest, repository IDs, roles, versions, exact
commits, tree identities, tracked-file counts, and report IDs, but no remote URL.

Pin Apache Maven 3.9.11 and its official SHA-512 in a separate toolchain policy. The bootstrap rejects
oversized, linked, duplicate, escaping, or excessive ZIP entries, extracts with create-new semantics,
and validates the Java 17 and Maven 3.9 minimums before atomic publication. `SUPPLY-047` binds its
policy and self-test to the automated security matrix.

## Consequences

The current preparation contains one TEAM Engine and seven ETS trees, all exact, clean, and bound to
the policy digest. All eight source trees complete Maven `install` with tests skipped under the
isolated verified toolchain and local repository. This proves source/toolchain buildability, not OGC
conformance: no suite was run against TasteGeo, no seven raw reports exist, and no runner or
component signature is created. Those external release gates therefore remain HOLD.
