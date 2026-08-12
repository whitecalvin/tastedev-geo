# ADR 0167: WCS linear interpolation uses typed no-data-aware GeoTIFF bilinear sampling

## Context

The WCS interpolation extension fixture requests the OGC linear method, but the GeoTIFF store
previously accepted only nearest sampling. Mapping the XML name without implementing sample
semantics would advertise a false capability.

## Decision

Implement bilinear sampling in the GeoTIFF store before enabling WCS linear interpolation. Map
output pixel centres into source pixel-centre coordinates, clamp at raster edges, and interpolate
the four neighboring samples. Preserve every supported scalar layout: integer results use rounded
and type-clamped values, while Float32 and Float64 retain floating-point output.

Treat configured no-data and non-finite samples as unavailable contributors. Renormalize the
remaining positive weights; when none remain, emit the configured no-data value or fail closed if
no representation exists. Keep all index, pixel, and byte arithmetic checked and retain the
existing query pixel and decoded-source limits.

Carry the selected interpolation into the post-store output-CRS warp, matching the pinned
GeoServer `GetCoverage.handleReprojection` contract that passes the spatial interpolation to its
`Resample` operation. Linear reprojection uses the same pixel-centre, edge, scalar conversion, and
per-selected-band no-data rules as the GeoTIFF reader. The adaptive coordinate warp remains
independent from sample interpolation, and all target/sample/index arithmetic stays checked.

Accept the uniform OGC nearest-neighbor and linear XML/KVP methods. Also accept the pinned
geographic Lat/Long and EPSG:3857 E/N per-axis XML and KVP forms only when defaulting unspecified
axes to nearest leaves both axes with the same supported method. Preserve axis identity through
XML normalization and validate the labels against the selected coverage CRS before losslessly
lowering to the uniform kernel. Accept the OGC axis URI form as well as the native labels.
Unknown, cross-CRS, duplicated, time-axis, and differing-method forms remain rejected. Cubic is
specified separately by ADR 0168.

## Consequences

File-backed GeoTIFF WCS scaling can now produce deterministic typed bilinear samples, including
no-data-aware results, through the same bounded streaming response, including when the result is
warped to a different supported output CRS. Axis-specific differing kernels, temporal axes, and
equivalent implementations for other raster backends remain unsupported and fail closed. The
current warp still materializes the bounded source and target sample planes, so constant-memory
scanline reprojection remains future work.
