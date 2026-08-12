# ADR 0329: Cascaded WMS available-layer inventory

## Status

Accepted for the bounded discovery inventory profile.

## Context

The source WMS layer controller computes `list=available` from live capabilities and subtracts
configured resources by native name. The Rust discovery path previously converted every discovered
layer directly into catalog resources and discarded the original layer-name inventory, so a later
resource deletion could not be distinguished from a remote layer that never existed.

## Decision

- Retain the ordered remote native layer names on each external WMS store when capabilities are
  successfully discovered and atomically published.
- Bound the inventory to 256 safe, unique external native names during catalog validation. Reject
  duplicate, unsafe, or over-limit inventories before publication.
- Make the new serialized field default to empty so durable state written by the preceding schema
  remains readable without migration or fabricated discovery data.
- Compute available names from the selected workspace/store inventory minus configured resource
  native names. Sort the response deterministically without contacting the upstream server during a
  REST read.
- Serialize XML as source-compatible `<list><wmsLayerName>…` and JSON as
  `{"list":{"string":[…]}}`, with shared output ceilings and XML escaping.
- Preserve not-found handling for unknown workspace/store and return not implemented only for an
  unknown or ambiguous list query.

## Verification

Catalog tests prove legacy deserialization defaults to an empty inventory and duplicate inventories
fail validation. External WMS publication tests prove discovery names enter the validated catalog.
REST contract tests verify exact available JSON/XML shapes and escaping. An authenticated HTTP test
shows an unconfigured discovered native layer while excluding a configured one, and keeps the
unknown list type fail-closed. Related formatting and all-target/all-feature Clippy checks pass with
warnings denied.

## Consequences

`list=available` now remains truthful after configured resource deletion and across durable catalog
recovery. Refresh freshness follows the existing explicit external-store rebuild lifecycle; periodic
capabilities refresh, full remote metadata/bounds, HTML, and live reference parity remain partial.
