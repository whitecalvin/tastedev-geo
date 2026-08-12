# ADR 0172: REST system status defaults to the non-collecting metric profile

## Context

GeoServer's `/rest/about/system-status` serializes 31 fixed metric definitions and lets an OSHI
collector fill operating-system, CPU, memory, filesystem, network, sensor, and JVM values. Its base
collector already defines a fallback in which every metric is unavailable and has the value
`NOT AVAILABLE`. Collecting or exposing host identifiers and capacity data by default would expand
the Rust management API's information-disclosure surface.

## Decision

Implement the exact 31 bounded metric identifiers, categories, priorities, descriptions, and units
from the target contract. Until an explicit privileged statistics policy and portable collector are
implemented, return every entry with `available=false` and `value=NOT AVAILABLE`, matching the
reference base-collector semantics. Do not inspect the host OS, CPU, process table, memory,
partitions, interfaces, sensors, environment, or JVM-equivalent data.

Use JSON as the extensionless default for this endpoint, with `.json`, `.xml`, and `.html`
representations. Preserve the `metrics.metric` JSON collection and `metrics/metric/value` XML
shape, cap each response at 64 KiB, and protect access with a distinct default-deny `system-status`
read resource plus the shared authentication, audit, rate, concurrency, and timeout controls.

## Consequences

Existing consumers receive the stable metric schema without gaining host reconnaissance data. The
endpoint is structurally compatible but real statistics, multi-value interface/partition entries,
numeric value formatting, privileged collection policy, and authenticated reference differential
evidence remain partial gaps.
