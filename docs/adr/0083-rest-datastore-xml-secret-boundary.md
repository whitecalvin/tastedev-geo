# ADR 0083: REST datastore XML secret boundary

## Status

Accepted for vector datastore list/get/create/update/delete. Literal database
connection fields and the broader GeoServer datastore XML vocabulary remain
unsupported.

## Context

GeoServer automation commonly uses `.xml` datastore resources, but accepting its
literal host, database, user, and password fields would bypass this project's
secret-reference boundary. The existing JSON profile stores only an environment
variable name for PostGIS and confines file URLs to the configured data directory.

## Decision

- `.json` and `.xml` collection and item paths select the representation
  explicitly; XML writes require `application/xml` or `text/xml`.
- The bounded XML parser accepts `name`, optional `workspace`, optional `type`,
  and allowlisted `connectionParameters` entries: `secretReference`, `schema`,
  and `url`. Parameter values may be direct text or a single `string` leaf.
- Attributes, unknown or duplicate fields, mixed content, processing
  instructions, DTDs, non-predefined entities, excessive depth, nodes, or bytes
  fail before mutation.
- PostGIS creation requires a secret-reference variable name. Literal host,
  database, user, or password fields are never accepted. File datastore URLs
  continue through canonical data-directory confinement.
- Detail responses expose only a `redacted` marker. XML and JSON use the same
  default-deny authorization and atomic catalog publication path.

## Consequences

Security-preserving XML automation can manage core PostGIS, Shapefile, and
GeoPackage datastore records without exposing connection values. Full GeoServer
datastore parameter compatibility, HTML, backend discovery, persistence restart
evidence, and authenticated live-reference differential remain pending, so
REST-001 stays partial.
