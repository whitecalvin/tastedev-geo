# ADR 0326: Cascaded WMS layer delete contract

## Status

Accepted for the configured-layer delete profile.

## Context

The source WMS layer controller prevents deletion while catalog layers publish a cascaded resource
unless `recurse=true`, in which case it removes the publishing layers before the resource. The Rust
catalog mutation path must preserve that graph invariant, restrict the operation to actual external
WMS resources, and publish or persist the result atomically.

## Decision

- Support DELETE on workspace-wide and store-scoped configured WMS layer item routes.
- Resolve only coverage resources owned by an external WMS store in the requested workspace and,
  when supplied, the requested store. Return not found for any other resource or scope.
- Reject deletion with forbidden while a publishing layer exists and recursion is disabled.
- With `recurse=true`, remove publishing layers and the resource in one validated catalog snapshot,
  while retaining the external WMS store. Layer-group references remain a conflict and prevent any
  publication.
- Require the default-deny workspace `wmslayers` write grant, serialize catalog mutations through
  the shared gate, and expose only the resulting generation header.
- Accept only an absent query or the exact `recurse=true` query contract.

## Verification

An authenticated HTTP regression verifies non-recursive refusal without generation change and
successful store-scoped recursive deletion with one generation increment. The resulting catalog
retains the store and has no resource or publishing layer. Existing recursive WMS store deletion
continues to pass independently. Related formatting and all-target/all-feature Clippy checks pass
with warnings denied.

## Consequences

Configured cascaded resources can be removed without leaving an invalid layer graph or deleting
their store. Create/update, independent available-layer discovery, HTML, live reference parity, and
restart behavior with a live rediscovery policy remain separate work.
