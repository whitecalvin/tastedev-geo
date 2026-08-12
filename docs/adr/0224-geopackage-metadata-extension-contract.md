# ADR 0224: GeoPackage metadata extension contract

## Status

Accepted.

## Context

The adapter accepted the common `gpkg_metadata` extension name but ignored its tables and
references. A malformed metadata hierarchy, dangling row target, or oversized metadata value
could coexist with a published feature schema. GeoPackage 1.4 Requirements 93–102 and 140 define
the extension's table, declaration, scope, and reference contracts.

## Decision

- Require `gpkg_metadata` and `gpkg_metadata_reference` together. For GeoPackage 1.2.1 and later,
  also require the exact two `read-write` table-level declarations; preserve the documented older
  registration gap while validating any objects or declarations that exist.
- Require the standard columns, nullability, defaults, `INTEGER PRIMARY KEY AUTOINCREMENT`, and
  both metadata foreign keys.
- Read metadata and references in deterministic order and fail closed above 10,000 rows. Require
  metadata to remain SQLite TEXT and cap each payload at 8 MiB without copying it during discovery.
- Validate the standard metadata scope registry, a bounded URI-shaped standard identifier, and a
  bounded MIME type.
- Interpret the case-insensitive base media type before parameters. Validate `json` and `+json`
  payloads with a non-materializing JSON parser after a quote-aware pre-scan limits nesting to 128
  and structural tokens to 100,000.
- Validate `xml` and `+xml` payloads as one well-formed document with at most 128 levels, 100,000
  elements, and 256 attributes per element. Reject DTDs and undefined entities, accept only a
  UTF-8 declaration consistent with SQLite TEXT, distinguish XML 1.0/1.1 character references,
  and permit ordinary comments and processing instructions.
- Preserve other MIME payloads as bounded opaque TEXT. Do not infer or impose a schema for a
  standard-specific media type that this adapter does not understand.
- Enforce the five reference-scope shapes exactly. Non-package references resolve through
  `gpkg_contents`; column and row scopes verify the actual column and parameterized rowid target.
- Require exact UTC-millisecond timestamps, an existing metadata file id, and an existing distinct
  parent id. Build the bounded file-to-parent graph and reject cycles of any length before
  publication.
- Metadata is validated but not exposed as a feature attribute or parsed as trusted XML/JSON.

## Verification

- A container exercising geopackage, table, column, row, and row/col references is accepted.
- Missing/wrong declarations; invalid metadata scope, URI, MIME, or SQLite type; malformed target
  shapes; missing columns/rows/file ids/parents; self-parenting; a three-node parent cycle; and
  invalid timestamps are rejected.
- Definition drift, an 8 MiB-plus-one payload, and 10,001 metadata rows are rejected; a 1.2.0
  container demonstrates the historical declaration gap.
- Malformed/trailing/deep JSON and malformed, multi-root, DTD-bearing, undefined-entity,
  non-UTF-8-declared, deep, excessive-node, and excessive-attribute XML are rejected. Structured
  vendor suffixes, XML 1.0/1.1 references, comments/processing instructions, and opaque media are
  accepted within the bounds.
- GeoPackage tests pass 55 cases with one deployment fixture ignored; Shapefile semantics and the
  catalog-to-WFS GeoPackage vertical remain green; related Clippy runs pass with warnings denied.

## Consequences

Metadata extension corruption and malformed common structured payloads now prevent feature
publication without materializing a metadata object tree or modifying the source. Media-specific
schema validation, non-UTF-8 structured encodings, deployment-owned fixtures, and live reference
differentials remain separate work.
