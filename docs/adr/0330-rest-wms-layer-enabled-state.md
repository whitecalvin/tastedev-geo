# ADR 0330: Cascaded WMS layer enabled state

## Status

Accepted for the configured external WMS resource profile.

## Context

The source `WMSLayerInfo` can remain configured while disabled. The Rust catalog previously inferred
enabled state from the presence of a publishing layer, so PUT `enabled=false` could not be represented
without deleting catalog structure and was rejected. Configured and available list semantics require
disabled resources to remain configured while OWS runtime routing excludes them.

## Decision

- Retain a bounded list of disabled native layer names on each external WMS store alongside its
  discovery inventory. The field defaults to empty for durable backward compatibility.
- Validate at most 256 safe unique disabled names before publication.
- PUT `enabled=false` adds the current native name to that set; true removes it. A native-name update
  transfers the disabled marker so state follows the resource atomically.
- Item GET reports the stored enabled state rather than inferring it from layer existence.
- External WMS raster assembly excludes disabled resources. A store with no enabled resources is
  reported as unavailable without performing outbound discovery or publishing routes.
- Configured list continues to include disabled resources, and available list continues to subtract
  them because disabled is not unconfigured.
- Recursive resource deletion and explicit creation remove stale disabled markers. Source-compatible
  POST remains enabled even when the input contains false.

## Verification

Catalog tests prove both discovery and disabled fields default safely from legacy state. An isolated
assembly test proves an all-disabled external WMS store performs no route activation. Authenticated
HTTP tests disable an existing resource, observe `enabled=false`, preserve it as configured, and prove
recursive delete plus explicit recreate leave no stale disabled marker. Related formatting and
all-target/all-feature Clippy checks pass with warnings denied.

## Consequences

Disabled cascaded resources persist and do not leak into OWS runtime routes. Per-resource runtime
health, automatic bounds calculation, periodic capability refresh, HTML, and live reference parity
remain partial.
