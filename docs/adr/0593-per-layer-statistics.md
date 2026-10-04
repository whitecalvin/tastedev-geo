# ADR 0593: Per-layer request statistics and slow requests

## Context

`Metrics` counted requests, outcomes and summed durations per service only. The admin monitor could
show that WMS was slow, but not which layer made it slow, which layers failed, or which layers
missed the tile cache. Operators also had no way to find the slowest individual requests.

## Decision

- **Per layer.** Every finished OWS request, whether buffered (`observed_response`) or streamed
  (`ObservedOwsStream`), passes the layer names it asked for to `Metrics::observe_layers`. The names
  are read by `request_layer_names` from `LAYERS`, `QUERY_LAYERS`, `LAYER`, `TYPENAMES`, `TYPENAME`,
  `COVERAGEID`, `IDENTIFIER` and `COVERAGE`. For each layer, `Metrics` keeps:
  - requests;
  - client errors;
  - server errors;
  - summed duration;
  - maximum duration.
- **Cardinality.** Statistics are bounded to 500 layers (`MAX_LAYER_STATS`), with later names
  counted under `(other)`. At most 16 names are taken from one request. A client error only counts
  for a layer that is already known, so mistyped or probing names do not grow the table.
- **Slow requests.** The same sample feeds a list of the 20 slowest requests of the last hour, with
  time, request id, service, operation, layers, status and duration.
- **Cache hits.** `FileTileCache` counts hits and misses per layer, bounded to 500 layers
  (`layer_counters`).
- **Endpoint.** `GET /admin/stats` returns `{layers:[{name, requests, clientErrors, serverErrors,
  durationMicros, maxMicros, cacheHits, cacheMisses}], slow:[…], limits}`. Layer names and request
  ids may be sensitive, so the endpoint needs the same REST "logs" read grant as `/admin/logs`, and
  the per-layer series are not added to the unauthenticated `/metrics`.
- **Admin console.** The monitor screen polls the endpoint every 10 seconds or more, through
  `GET /api/tastegeo/stats`. It shows:
  - a layer table that can be sorted by requests, average or maximum response, errors, or lowest
    cache hit rate, and filtered by name;
  - the slow request table.
  
  Servers without the endpoint, such as GeoServer, get a one-line note instead.

## Consequences

Operators can tell which layer is busy, slow, failing or poorly cached since the last start. The
counters live in memory and reset when the server restarts. Statistics are kept per name as
requested, and a layer group counts as its own name.
