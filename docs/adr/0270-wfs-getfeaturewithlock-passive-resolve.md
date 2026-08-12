# ADR 0270: GetFeatureWithLock passive resolve profile

## Status

Accepted for WFS 2.0 `resolve=none`; active association traversal remains unsupported.

## Decision

The bounded `GetFeatureWithLock` KVP and XML profiles accept an omitted `resolve` value or the
case-insensitive value `none`. This is a passive selection directive and does not change query,
lease, paging, or serialization behavior.

`resolve=local`, other active traversal modes, `resolveDepth`, and `resolveTimeout` fail before
datastore or lease work. Capabilities advertise only the implemented `none` value rather than the
reference server's broader `none/local` list.

The reference source routes resolve values into datastore hints and advertises `none/local`. The
core Rust feature model has no association-link traversal contract, so claiming `local` would be
silent semantic loss.

## Consequences

- KVP inherits the common GetFeature resolve validator and XML applies the same rule explicitly.
- Tests cover KVP and XML acceptance of `none`, active/depth/timeout rejection, and exact
  capability advertisement.
- Active association traversal remains a separately tracked compatibility gap.

