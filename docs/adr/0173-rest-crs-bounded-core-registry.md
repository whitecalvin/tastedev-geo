# ADR 0173: REST CRS advertises only the bounded core registry

## Context

The target `CRSController` exposes the full GeoTools authority registry with paging, authority and
substring filters, WKT lookup, and JSON definition metadata. GeoServer-Rust currently has verified
identifier, axis, unit, and transformation behavior only for CRS:84 and EPSG 4326, 3857, 5179, and
5186. Advertising the rest of EPSG without a versioned CRS database would be false capability.

## Decision

Expose only those five definitions through authenticated `/rest/crs.json`, `/rest/crs/authorities`,
and `/rest/crs/{identifier}.wkt|json`. Keep stable authority-then-numeric order, substring search,
case-insensitive authority selection, offset/limit page metadata, a maximum page size of 200, and
404 for an unregistered identifier. Bound query text to 2 KiB, filter values to 256 bytes, reject
duplicate known parameters, and cap JSON output at 64 KiB.

Use constant independently specified WKT definitions. Provide native and WGS84 extents only where
the current core contract has evidence; leave the native bbox null for EPSG 5179/5186 instead of
inventing a projected envelope. Apply the distinct default-deny `crs` read resource and shared
authentication, audit, rate, concurrency, and timeout controls.

## Consequences

Clients can discover and retrieve every CRS the Rust core profile claims to transform, while
unsupported identifiers fail visibly. Full EPSG/GeoTools authority parity, user projection files,
versioned database distribution, exact WKT dialect and authoritative extents, and authenticated
reference differential evidence remain partial gaps.
