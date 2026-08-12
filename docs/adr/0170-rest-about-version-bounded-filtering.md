# ADR 0170: REST About version uses bounded static compatibility metadata

## Context

GeoServer's authenticated `/rest/about/version` controller returns selected classpath manifest
attributes for the GeoServer, GeoTools, and GeoWebCache components. It supports HTML, JSON, and
XML plus Java regular-expression filters over manifest name, an inclusive name range, property
key, and property value. Scanning the Rust host, dependency files, or environment to imitate a JVM
classpath would expose deployment details and would invent components that are not running.

## Decision

Expose one stable `GeoServer` compatibility resource backed only by compile-time Rust package
metadata. Its bounded `Version` property uses `CARGO_PKG_VERSION`; no source path, environment
value, build timestamp, revision, dependency list, or connection detail is read or returned. Keep
the GeoServer JSON `about.resource` array with `@name`, the XML `about/resource` shape, and the
HTML `About:` heading. Support extension and `Accept` representation selection.

Parse at most 4 KiB of query text and five unique recognized parameters, with each pattern capped
at 256 bytes. Apply `manifest`, paired `from`/`to`, `key`, and `value` in GeoServer's order. Use
Rust's linear-time regex engine with explicit compiled-program limits and whole-string matching.
Unsupported Java-only regex constructs, malformed patterns, duplicates, and excessive input
return a non-disclosing 400 instead of invoking a backtracking engine. Empty filtered results remain
a successful empty model.

Use the existing default-deny REST boundary with a distinct `about-version` read resource, Basic
challenge, audit event, rate/concurrency controls, and a 64 KiB response ceiling.

## Consequences

Existing clients can retrieve and filter a deterministic high-level version document without
gaining a host or secret enumeration endpoint. Exact Java regex compatibility, GeoTools and
GeoWebCache manifests, build revision/timestamp fields, dynamic `/about/manifest` discovery, and
authenticated reference differential evidence remain partial gaps. The bounded static manifest
collection is specified separately by ADR 0171.
