# ADR 0016: Raster catalog identity and coverage routing

## Status

Accepted for the read-only core profile.

## Decision

- Catalog stores and resources carry backward-compatible kind discriminators. Vector stores may publish feature resources and raster stores may publish coverage resources; mismatched graphs fail validation.
- The data directory importer recognizes core `coverageStore` and `coverage` descriptors for GeoTIFF/COG. Local file references are canonicalized, must resolve to a regular file within the migrated data directory, and never follow an external path. Remote sources must be credential-free HTTPS URLs without query or fragment components.
- Coverage public names and source-native names are separate. `RoutedRasterStore` translates schema lookup and raster queries while exposing the capability intersection of every route.
- Raster assembly opens every declared coverage under fixed source-byte and backend limits. Any missing metadata, unsafe source, decode failure, or duplicate route prevents the complete logical raster store from being activated.
- Remote COG assembly derives one exact hostname allowlist entry from the already constrained URL. The GeoTIFF adapter remains responsible for public-DNS validation, address pinning, strict range responses, redirect/proxy refusal, and request/cache/time limits.

## Consequences

WMS can consume vector and raster registries built from the same validated catalog without guessing a resource type or accepting an ambiguous binding. Local raster migration currently requires the source file to be contained in the data directory; explicitly configured external files are reported as unsupported dependencies. Coverage dimensions, layer styles, remote credentials, mosaics and non-GeoTIFF coverage formats remain compatibility gaps.
