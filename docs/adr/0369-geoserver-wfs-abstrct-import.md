# ADR 0369: Import GeoServer's historical WFS abstract spelling

## Context

GeoServer persists the global WFS service abstract under the historical `abstrct` XML element.
The bounded data-directory importer recognized only the canonical `abstract` spelling, so a valid
configured abstract was dropped before the WFS Capabilities snapshot was assembled. Checked-in,
sanitized reference evidence preserves the resulting service-identification abstract.

## Decision

Accept either `abstract` or `abstrct` when importing bounded global service metadata. Apply the
same text limits and control-character policy to both spellings. If both are present with different
normalized values, reject the service document as malformed instead of choosing one silently. If
both are equal, prefer the canonical representation without changing the resulting snapshot.

## Consequences

Existing GeoServer WFS data directories retain their configured service abstract in the Rust
Capabilities response. Canonical configuration remains portable, while ambiguous dual-field input
fails closed. A fresh live differential is deferred until the uninterrupted endurance run finishes
so concurrent reference traffic cannot contaminate its release evidence.
