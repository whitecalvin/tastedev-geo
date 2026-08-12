# ADR 0164: WCS preserves bounded homogeneous multiband samples

## Context

The WCS encoder supported one scalar band and three/four unsigned or floating RGB layouts. A valid
two-band selection, more than four scientific bands, or signed multiband data was rejected even
though the query, assembler, output limit, and TIFF format can preserve those samples. Treating an
arbitrary second band as alpha or arbitrary triples as visual RGB would invent semantics absent
from the coverage metadata.

## Decision

Allow one through 256 selected bands when every selected band has the same raster data type. Keep
the existing RGB/RGBA photometric encoding for the already supported three/four-band unsigned and
floating layouts. Encode every other multiband layout from a scalar base sample plus TIFF
`ExtraSamples=Unspecified`, retaining caller-selected order and the existing integer or floating
sample format. The fixed 256-band ceiling bounds TIFF tag and temporary metadata growth; the raw
sample and encoded file limits remain authoritative.

Preserve duplicate and overlapping RangeSubset selections in caller order, matching GeoServer's
documented remix behavior. Query each native source band at most once, then copy its bounded chunk
into every selected output position in the assembler. Reject empty, heterogeneous, oversized,
incomplete, mistyped, or out-of-range band layouts before publication. Do not infer alpha
association, color interpretation, no-data, or per-band units that the catalog does not represent.

## Consequences

Two-band, duplicated, and broader scientific selections can round-trip their sample values without
pretending to be RGB or multiplying backend work. TIFF readers expose non-visual layouts as
multiband data with unspecified extra samples. Heterogeneous sample types, more than 256 output
bands, rich range metadata, explicit alpha association, and no-data metadata remain unsupported.
