# ADR 0226: GeoPackage attributes table and view contract

## Status

Accepted.

## Context

The adapter validated generic `attributes` contents rows only as existing SQLite objects. A
malformed attributes table or view could therefore coexist with otherwise publishable feature
schemas. GeoPackage 1.4 Requirements 5, 118, 119, and 151 define the relevant declaration,
contents, table-key, and view-key contracts.

## Decision

- Validate every lowercase `attributes` contents target before publication and expose it as a
  geometry-free, CRS-free read-only feature type through the common vector-store contract.
- Bound the profile to 1,024 contents objects, 1,024 columns per object, and 100,000 rows per
  attributes object.
- Require attribute tables to declare only GeoPackage core data types, including positive
  `TEXT(n)` and `BLOB(n)` forms already supported by the shared type contract.
- Require exactly one declared `INTEGER PRIMARY KEY` that is an SQLite rowid alias. Reject
  missing, non-integer, composite, indexed, and `WITHOUT ROWID` primary-key forms.
- Require attribute views to expose `INTEGER` as their first declared column and require every
  runtime key value to be a non-null SQLite INTEGER that is unique within the view.
- Do not decode all attribute payload values during activation. Values are decoded lazily during
  bounded queries and use the same scalar, aggregate-row, cancellation, filter, sort, paging, and
  streaming limits as spatial feature tables. Spatial predicates and BBOX remain invalid for an
  attributes schema.
- Apply the 256 published-type ceiling to the combined feature and attributes set so adding
  non-spatial objects cannot bypass the activation bound.

## Verification

- A table using every supported core scalar declaration and a real view over that table are
  accepted together with the feature fixture.
- TEXT primary keys, missing and composite primary keys, unsupported declarations, and
  `WITHOUT ROWID` tables are rejected.
- Views with a non-INTEGER first declaration and runtime duplicate, NULL, or TEXT keys are
  rejected.
- A real 100,001-row object and a 1,025-column table are rejected at deterministic ceilings.
- Direct store tests publish a table and view, then query scalar projection, predicate, sort,
  paging, and ResourceId semantics. A mixed feature+attributes container above 256 published types
  is rejected.
- A catalog bootstrap test routes spatial and attributes resources from one read-only container and
  returns the attributes row through WFS 2.0 GeoJSON with a null geometry without modifying the
  source or creating SQLite sidecars.
- The same bootstrap is wrapped by the production reloadable catalog and lists both resources
  through REST. The attributes detail preserves its native/store/namespace identity, advertises no
  SRS, and a read-only principal cannot mutate it; the source remains unchanged.
- GeoPackage tests pass 55 cases with one deployment fixture ignored, and focused server plus
  all-target/all-feature Clippy pass with warnings denied.

## Consequences

Malformed non-spatial contents can no longer be silently ignored while vector schemas are
published. Attributes are intentionally read-only and are not treated as WMS renderable geometry.
Deployment-owned fixtures and live reference differentials remain separate work.
