# ADR 0249: GetFeatureWithLock KVP preserves GML lock tokens and rejects browser cross-origin writes

## Context

The WFS 2.0 locking implementation accepted only XML POST even though GeoServer also routes the
common GetFeature KVP query shape into GetFeatureWithLock. Adding alternative response encodings
without a defined lock-token transport could create a lease that the client cannot use or release.
KVP also permits a state-changing lease acquisition over HTTP GET, so method-only CSRF protection
is insufficient.

## Decision

The service accepts one bounded WFS 2.0 KVP query for GetFeatureWithLock. It reuses the common
type, filter, BBOX, projection, sort, startIndex and count parsing, then resolves the published
catalog type and lowers the filter against its schema. Aggregate paging remains outside the store
query so the same pre-acquisition and post-acquisition snapshot logic is used as XML POST.
ADR 0250 adds bounded RESOURCEID selection and type inference to that common KVP path.

Expiry is a required positive number of seconds and lockAction is exactly ALL or SOME. The output
is restricted to GML 3.2, including its root lockId attribute; hits and non-GML encodings fail
closed before a lease is acquired. Multi-query grouping, joins, stored queries and resolve
parameters remain outside this KVP profile.

The HTTP dispatcher classifies GetFeatureWithLock as a write regardless of HTTP method. A request
with Origin or a Sec-Fetch-Site value other than same-origin or none is denied before
authentication and execution. Ordinary WFS reads and non-browser service clients are unchanged.

## Consequences

Parser tests cover valid shaping, clamping, expiry, action, version, encoding, hits and duplicate
parameters. An authenticated HTTP test first proves that a cross-origin KVP request is rejected,
then obtains a GML token without browser metadata and verifies exact feature authorization and
release. The existing REST browser-write regression remains green. Alternative output formats,
multi-query KVP grouping and live reference differential evidence remain pending.
