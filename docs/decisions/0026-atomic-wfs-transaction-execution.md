# ADR 0026: Atomic WFS transaction execution

## Status

Accepted as an internal contract; the public WFS-T profile remains disabled.

## Decision

- A WFS transaction plan is an ordered list of typed Insert, Update and Delete operations. The service executes the entire list through exactly one datastore `ReadWrite` transaction.
- Before opening a transaction, the service requires `Transactions` and every operation-specific Insert/Update/Delete capability. Missing capability fails closed without invoking the backend.
- Any operation failure triggers explicit rollback and returns a stable non-disclosing WFS query error. Successful operations are published only by the final commit. Insert counts and identifiers plus update/delete counts are accumulated without exposing backend details.
- HTTP `Transaction` and `LockFeature` envelopes are bounded and classified as `Write` by the common authorization boundary before feature values or filters are interpreted. Read-only bearer roles receive no write grant.
- The dispatcher passes the already authenticated and authorized principal to the selected OWS handler as request-scoped metadata. Handlers never receive the credential, and direct/internal calls may explicitly supply no principal; owner-bound operations must reject that case.
- The WFS 2.0 Transaction parser accepts a bounded Insert/Update/Delete profile, resolves every public type and property against the catalog schema, decodes scalar values by declared type, and accepts geometry only as bounded GML with a CRS matching the schema. DTD, entities, processing instructions, unknown properties, duplicate values, unfiltered deletes, binary values, and unsupported transaction attributes fail closed.
- After authorization, the WFS handler parses the full transaction, invokes the atomic executor, and emits a bounded `TransactionResponse` only after commit. XML identifiers are escaped and an oversized result produces no partial document.
- Production routed stores continue withholding all write capabilities until a single-route or coordinated atomic writer passes backend conformance tests.
- The initial lock registry acquires a bounded set of feature identities atomically, binds every lease to the authenticated owner, enforces active-lock and expiry limits, releases only matching owner/token pairs, and lazily removes expired leases. Its monotonic token is an internal correlation identifier rather than a bearer credential; owner authorization is always required.
- The WFS 2.0 lock core profile accepts exactly one catalog-resolved `Query`, optional bounded FES filter, positive seconds-based expiry, and `lockAction=ALL`. It obtains matching IDs through a capability-negotiated bounded stream and acquires them in one registry critical section. A conflict leaves no partial lease. The response contains one `FeaturesLocked` collection and escaped `ResourceId` values.
- The GeoServer `ReleaseLock` KVP extension is classified as `Write`, requires exactly one bounded lock ID, and releases only when the authenticated subject owns the lease. `SOME`, multiple queries/types, stored queries, renewal by `lockId`, permanent locks, and unauthenticated owner fallback fail closed.

## Consequences

The service has a tested all-or-nothing mutation boundary, schema-aware XML/GML parsing, post-authorization handler path, owner-bound LockFeature/ReleaseLock core path, and concrete capability gate that prevents accidental writes through read-only production assemblies. Process-local locks are lost at restart/reload and do not coordinate replicas. Lock renewal/SOME/multi-query semantics, durable/distributed lock coordination, PostGIS write transactions, capability advertisement, and reference differential tests remain required before WFS-T can be publicly enabled.
