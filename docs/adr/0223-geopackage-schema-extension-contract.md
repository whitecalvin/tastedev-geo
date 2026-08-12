# ADR 0223: GeoPackage schema extension contract

## Status

Accepted.

## Context

The common extension mechanism accepted `gpkg_schema` declarations without validating the
registered tables or their values. Malformed column references and constraints could therefore
coexist with a published feature schema. GeoPackage 1.4 Requirements 103–114 and 141 define the
two tables, declaration rows, references, and range/enum/glob value rules.

## Decision

- For GeoPackage 1.2.1 and later, require the two exact `gpkg_schema` declarations and both
  ordinary tables whenever the extension is present. Preserve the earlier-version compatibility
  gap documented by the standard, while still validating every table or declaration that exists.
- Require the standard columns, nullability, primary/unique keys, and no defaults. Accept the
  original GeoPackage 1.0 `minIsInclusive`/`maxIsInclusive` names only for 1.0.x containers.
- Read each table in deterministic order and fail closed above 10,000 rows. Bound descriptive and
  constraint text to 4 KiB and identifiers to the existing 256-byte metadata limit.
- Require each data-column table reference to appear in `gpkg_contents` or `gpkg_extensions`, the
  referenced column to exist, and every non-null lowercase constraint name to resolve.
- Permit non-null `mime_type` only when the referenced column has a core BLOB declaration. Parse
  the value as a bounded RFC token media type with optional token or safely quoted parameters;
  other column types require NULL as specified by the extension table.
- Enforce exact lowercase range/enum/glob types. Ranges require finite numeric `min < max`, null
  value, boolean inclusive flags, and a unique constraint name. Enum/glob values are required and
  their numeric/inclusive fields are null; glob names are unique.
- Validate metadata only. Do not silently apply these optional application constraints as SQL
  predicates or change the public feature schema without a separately specified mapping.

## Verification

- A valid modern extension with range, repeated enum, and glob constraints is accepted, as is an
  isolated GeoPackage 1.0 legacy constraint table.
- Missing/wrong declarations, dangling table/column/constraint references, MIME on non-BLOB
  columns, malformed/oversized media types, mixed-case or unknown constraint types, invalid range
  bounds/flags/value, invalid enum/glob fields, duplicate glob names, and 10,001 rows are rejected.
- Type, nullability, primary/unique-key, and modern column-name drift are rejected with real SQLite
  definitions.
- GeoPackage tests pass 51 cases with one deployment fixture ignored; Shapefile semantics and the
  catalog-to-WFS GeoPackage vertical remain green; related Clippy runs pass with warnings denied.

## Consequences

Schema-extension metadata is fail-closed before feature publication and the source container is
never modified. Applying constraints to write paths, deployment-owned fixtures, and live
reference differentials remain separate work.
