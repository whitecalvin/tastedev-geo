# ADR 0241: GetFeatureWithLock uses one bounded GML snapshot

## Context

LockFeature and owner-bound Transaction tokens were available, but clients could not request and
lease one feature result in the WFS `GetFeatureWithLock` operation. Advertising the reference
server's wider operation without an exact response token, bounded acquisition, and cleanup on
serialization failure would overstate compatibility.

## Decision

Implement a deliberately narrow WFS 2.0 XML POST profile: one `Query`, one optional bounded FES
filter, positive expiry, `lockAction=ALL`, and GML 3.2 output. ADR 0246 extends the action profile to
`lockAction=ALL|SOME` while retaining the same bounded single-query and lease-protected snapshot.
KVP GET, projection,
sorting, paging, joins, hits, and non-GML output remain rejected and are not advertised.

The operation is classified as a write at the common authorization boundary, so the complete XML
query is interpreted only after authentication and write authorization. Execution discovers and
validates the schema, negotiates the query capabilities, consumes the feature stream under the
request scan/feature limits, validates each feature, and rejects duplicate IDs. It then atomically
leases every raw `(type, feature-id)` key to the authenticated owner. After acquisition, it executes
the same bounded query again and serializes only this lease-protected current snapshot. The two ID
sets must match exactly; an added, removed, or replaced result releases the token and fails without a
partial response. Attribute changes that committed before acquisition are therefore represented by
their current revalidated values rather than the stale candidate values. If revalidation or bounded
serialization fails after acquisition, the executor attempts to release the new token before
returning the error.

Capabilities exposes GetFeatureWithLock only when an explicit lock backend and vector store are
active. It advertises XML POST, GML 3.2, and `lockAction=ALL|SOME`. Legacy WFS versions remain
read-only for this operation.

## Consequences

The token returned by GetFeatureWithLock can be supplied directly to the owner-bound Transaction
path and is released by `releaseAction=ALL` after commit. The response cannot contain a feature that
was not included in the successful lease acquisition.

ADR 0243 mutation permits make a cooperating writer conflict with acquisition while it is active,
and the post-acquisition re-read removes the stale-candidate window after an earlier writer commits.
The datastore and lock backend are still not one distributed atomic resource: an external writer
that does not honor application leases can race after revalidation, and inserts can create query
phantoms outside the acquired ID set. Cleanup after revalidation or output failure is best-effort.
Non-cooperating writer coordination, broader query/output profiles, multi-process live
PostGIS evidence, and reference differential therefore remain partial rather than complete. Public
errors and evidence do not include secrets or connection details.

ADR 0245 applies the same post-acquisition ID-set revalidation principle to multi-query
`LockFeature` ALL/SOME responses.

ADR 0247 adds bounded paging, projection, and sorting while preserving the same lease-protected
post-acquisition query semantics.

ADR 0248 extends that contract to a query-order aggregate page spanning multiple feature types and
namespaces under one atomic ALL/SOME token.
