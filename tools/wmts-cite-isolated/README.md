# Isolated WMTS sample-dimension fixture

Copy the example to the root of an isolated candidate data directory as
`tastegeo-wmts-dimensions.json`, then replace `cite:dimensioned` with an existing published layer.
The candidate imports only schema version 1, requires every layer reference to exist, and rejects
symlinks, duplicate identifiers or values, unknown fields, invalid defaults, and oversized input.
The official full-applicability profile requires at least two dimensions on one bounded layer so
TEAM Engine activates its optional sample-dimension and `TileMatrixSetLimits` groups.

This fixture is candidate configuration. It does not mutate the shared GeoServer or its data
directory. A new official WMTS result may change applicability evidence only after the runner binds
the report to the same clean source and native binary used by the other six suites.
