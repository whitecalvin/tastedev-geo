# ADR 0169: REST About status exposes only bounded runtime modules

## Context

GeoServer provides authenticated `/rest/about/status` HTML, JSON, and XML representations plus a
case-insensitive single-module route. Its JVM implementation discovers arbitrary extension
statuses and manifest metadata from the classpath. Reproducing that discovery with invented Java
entries would be misleading and could expose host or dependency details outside the Rust runtime
contract.

## Decision

Expose only compiled, verified Rust runtime modules through `/rest/about/status`, `.json`, `.xml`,
and `/{target}`. Begin with stable `gs-main` and `gs-wcs` identities, boolean available/enabled
state, component name, and the package version. Keep response data compile-time bounded and free
of host paths, environment values, dependency manifests, or mutable diagnostic messages. A target
match is ASCII case-insensitive and an unknown target returns 404 without reflecting the input.

Apply the normal default-deny REST authentication, `about-status` read authorization, audit, rate,
concurrency, and response limits. Anonymous OGC-read grants do not grant this endpoint.

## Consequences

Operators can inspect a small, deterministic module-status contract in the three core formats and
existing security controls apply consistently. Dynamic plugin status, full manifest discovery,
system status, and exact GeoServer HTML/XStream document equivalence remain partial REST gaps and
require differential evidence before completion. Bounded static version filtering is specified
separately by ADR 0170.
