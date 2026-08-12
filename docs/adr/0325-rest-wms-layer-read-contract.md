# ADR 0325: Cascaded WMS layer read contract

## Status

Accepted for the configured-layer read profile.

## Context

GeoServer exposes cascaded WMS resources through workspace-wide and store-scoped WMS layer REST
controllers. The Rust catalog already publishes resources discovered while creating an external WMS
store, but it did not expose those configured resources through the corresponding REST routes.
Remote capabilities are not retained as a separate unconfigured-layer inventory, so reporting an
empty `list=available` result would incorrectly claim that discovery profile.

## Decision

- Expose bounded JSON and XML configured-layer list and item reads at both workspace-wide and
  store-scoped WMS layer routes.
- Select only resources backed by an external WMS store in the requested workspace, order list
  members deterministically, and return not found for an unknown workspace, store, or item.
- Use the catalog resource native name and CRS, the unqualified store name, and current layer
  publication state in item representations. Do not serialize capabilities locations or credential
  references.
- Apply the default-deny workspace `wmslayers` read authorization boundary before catalog access and
  keep response serialization within the configured output limit.
- Accept the source controller's `configured` default and Boolean `quietOnNotFound` syntax. The
  temporary `list=available` limitation described here is superseded by ADR 0329.
- Keep WMS layer create, update, and delete outside this read-only increment.

## Verification

REST contract tests verify deterministic links, XML escaping, output ceilings, and bounded item XML.
An authenticated server test traverses both route scopes, checks configured list and item fields,
accepts `quietOnNotFound=true`, rejects the unsupported available list, and returns not found for an
unknown store. Related formatting, focused tests, and all-target/all-feature Clippy checks pass with
warnings denied.

## Consequences

Configured cascaded WMS layers are inspectable without disclosing upstream connection material.
Mutation semantics were extended by ADRs 0326–0328 and available-layer discovery by ADR 0329. HTML
representations and live reference differentials remain partial and must not be reported complete.
