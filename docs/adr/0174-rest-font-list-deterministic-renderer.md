# ADR 0174: REST font list reflects only the deterministic renderer

## Context

GeoServer lists fonts found by the host Java graphics environment. GeoServer-Rust currently renders
text exclusively with the embedded `font8x8::BASIC_FONTS` bitmap table. Enumerating operating-system
fonts would make the response deployment-dependent and would claim rendering support that does not
exist.

## Decision

Expose the single stable name `font8x8 Basic` through authenticated `/rest/fonts`, `.json`, and
`.xml`. Preserve the JSON `fonts` array and XML `fonts/entry` collection shapes, cap output at
64 KiB, and apply the distinct default-deny `fonts` read resource plus shared authentication,
audit, rate, concurrency, and timeout controls. Do not scan host font directories or registries.

## Consequences

The advertised list is deterministic and truthful for the active renderer. System fonts, custom
font installation, fallback families, style-family selection, Unicode beyond the embedded table,
and authenticated reference differential evidence remain partial gaps.
