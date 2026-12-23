# Container runbook

## Build

Build from the independent Rust repository so the lockfile and pinned Rust toolchain are the complete context:

```text
docker build --pull --tag geoserver-rs:candidate .
```

The runtime image uses numeric user and group `10001`, binds port 8081 through `GEOSERVER_RS_LISTEN_ADDRESS`, and includes certificate roots for verified outbound TLS. Do not bake credentials or a data directory into the image.

## Run read-only

Mount the source data directory read-only and provide secrets through the orchestrator secret facility. The following is a shape, not a source of secret values:

```text
docker run --rm --read-only --cap-drop=ALL --security-opt=no-new-privileges \
  --tmpfs /tmp:rw,noexec,nosuid,size=16m \
  --mount type=bind,source=<data-dir>,target=/data,readonly \
  --env GEOSERVER_DATA_DIR=/data \
  --env GEOSERVER_RS_ONLINE_RESOURCE=<public-ows-url> \
  --publish 8081:8081 geoserver-rs:candidate
```

Liveness is `/health/live`; readiness is `/health/ready`. Keep management and OWS authentication environment variables in the runtime secret store and never place their values in command history, image labels, logs, or diagnostics.

Vector predicate scans default to a ceiling of 1,000,000 features. Set `GEOSERVER_RS_MAX_SCAN_FEATURES` only to a strict decimal value from 10,000 through 100,000,000 after workload measurement. Invalid, zero, signed, whitespace-padded, output-ceiling-breaking, and over-maximum values fail startup.

A map draws a layer of more than 100,000 features in batches of that many, so a request holds one batch in memory. Set `GEOSERVER_RS_MAX_MAP_FEATURES` (1 through 1,000,000) to change the batch. Heat maps and point stackers gather every batch before they are drawn, and vector tiles are encoded in the same batches. Features are left out only after 20 seconds of batches, 20,000,000 features, the scan ceiling above or, in a vector tile, the output size limit; the server log and the layer statistics of the console then name the layer.

The default security profile denies OGC requests. Set `GEOSERVER_RS_ALLOW_ANONYMOUS_READ=true` only when the deployment intentionally exposes read-only WMS/WFS/WMTS/WCS. Invalid values and combinations with bearer-token settings fail startup; the anonymous profile never grants writes or administration.

## Shutdown and rollback

The process handles SIGTERM and SIGINT through the same graceful drain path. The data directory remains read-only, so application rollback is an image reference change: stop routing new traffic, wait for readiness removal and connection drain, then restore the previously verified immutable image digest. Database-backed feature locks or transactions require their separately rehearsed database backup/migration rollback; changing the image alone does not roll back external state.

This runbook does not prove the image build, read-only execution, signature, backup restoration, or rollback rehearsal. Record those commands and immutable digests in the acceptance evidence before marking the operational gate complete.
