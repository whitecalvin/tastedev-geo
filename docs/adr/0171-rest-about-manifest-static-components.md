# ADR 0171: REST About manifest enumerates only static runtime components

## Context

GeoServer's `/rest/about/manifest` scans every selected JVM classpath manifest and returns its
attributes. A Rust server has no equivalent stable classpath, and walking the executable's host
directories or dependency metadata would create an information-disclosure endpoint whose output
varies by build and deployment.

## Decision

Expose a deterministic compile-time collection for `gs-main`, `gs-wcs`, `gs-wfs`, `gs-wms`, and
`gs-wmts`. Each resource contains only `Implementation-Version` from `CARGO_PKG_VERSION` and the
constant `GeoServerModule=core`. The collection is sorted by resource name and uses the same
bounded HTML, JSON, XML, name/range/property filtering, output ceiling, and linear-time regex
policy as ADR 0170.

Protect the endpoint with its own default-deny `about-manifest` read resource and the existing
authentication, audit, request rate, concurrency, and timeout boundaries. Never read host paths,
Cargo metadata at runtime, environment values, source revisions, timestamps, credentials, or
connection configuration for this response.

## Consequences

Clients can enumerate and filter the compiled core service surface without learning deployment
internals. Exact Java JAR names and arbitrary manifest attributes, extensions and plugins, Java-only
regex constructs, and authenticated reference differential evidence remain partial gaps.
