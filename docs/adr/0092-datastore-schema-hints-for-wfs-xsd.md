# ADR 0092: datastore schema hints for WFS XSD

## Status

Accepted for the bounded Shapefile/DescribeFeatureType core profile.

## Context

The portable datastore schema deliberately represents DBF numeric values as floating point and
all geometries through one safe geometry value type. That is sufficient for queries but loses the
physical declarations required to reproduce GeoServer's WFS XSD: zero-scale DBF Numeric fields
are `xsd:long`, and Shapefile PolyLine/Polygon schemas are multipart GML property types.

## Decision

- `VectorStore` exposes optional, typed `SchemaTypeHints`; the default is empty and routed stores
  translate public names to native names before delegating.
- Hints are closed enum values rather than backend-provided QName strings, preventing XML type
  injection and keeping protocol mapping in WFS.
- The Shapefile adapter reads only the bounded DBF header (maximum 1,024 descriptors), validates
  its exact descriptor layout and terminator, and marks zero-scale Numeric fields as Integer64.
  It derives Point/MultiPoint/MultiCurve/MultiSurface from the declared Shapefile header type.
- WFS emits the GML 3.2 schema import, feature namespace, complex type before global element,
  geometry-first property order, explicit cardinality, qualified feature type, and safe mapped
  XSD/GML property types. Generic stores retain the previous portable fallback types.

## Evidence

Malformed/truncated DBF headers fail store activation. Unit tests cover bounded numeric and geometry
hints and their WFS serialization. The committed same-data-dir `sf:roads` DescribeFeatureType and
GetFeature fixtures both have exact semantic XML/GeoJSON parity with the reference server through
`tools/test-wfs-success.ps1`.

## Consequences

Backend-specific physical schema fidelity is available without coupling WFS to Shapefile code.
Z/M/multipatch remain unavailable and are not hinted or advertised. Additional GeoPackage/PostGIS
precision and geometry hints can be implemented independently when a live differential requires
them.
