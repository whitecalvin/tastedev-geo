# ADR 0239: Shared PostGIS backends coordinate multi-relation WFS transactions

## Context

ADR 0238 activated production WFS transactions for one routed relation. A GeoServer datastore
commonly publishes several PostGIS relations, but the former assembler constructed one independent
`PostgisStore` per relation. Even with one connection profile, those objects had different runtime
identities and could not truthfully claim one cross-relation transaction.

## Decision

Add `PostgisCatalogStore`, which discovers at most 256 explicitly named relations through one
validated connection profile and dispatches reads by native type. Its transaction opens exactly one
database connection and retains the fixed relation/schema map, so query, insert, update, and delete
for any mapped type execute inside the same `BEGIN`/commit/rollback boundary. Duplicate native table
names are discovered once to support multiple public aliases.

Generalize `RoutedVectorStore` transaction activation from one route to any non-empty route set whose
members all point to the same `Arc<dyn VectorStore>` and whose shared backend advertises the complete
Transactions/Insert/Update/Delete contract. A routed transaction snapshots the public-to-native map
and validates every operation before forwarding it to the one backend transaction. Adding a route
clears activation until the identity/capability invariant is checked again.

Production database assembly now constructs one `PostgisCatalogStore` per catalog datastore, routes
all of that datastore's resources to the shared backend, and enables writes only after the invariant
passes. The outer service router can therefore advertise WFS Transaction for multiple feature types
when they all belong to that one datastore. Routes spanning different datastore backends remain
read-only because no distributed transaction is claimed.

Optional write operations are advertised as XML POST only. Transaction publishes its implemented
GML 3.2 input format and `releaseAction=ALL`; LockFeature publishes the implemented
`lockAction=ALL|SOME`. Unsupported KVP GET and Transaction `releaseAction=SOME` are not advertised.

## Consequences

One PostGIS datastore may atomically mutate multiple published relations without a Rust-side
two-phase commit. Cross-datastore writes, distributed recovery, live multi-relation commit/rollback,
and reference differential remain unverified or unsupported and must stay partial. Connection values
and backend diagnostics remain outside public errors, logs, fixtures, and capability documents.
