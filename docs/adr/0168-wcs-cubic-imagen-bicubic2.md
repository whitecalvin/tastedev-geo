# ADR 0168: WCS cubic uses the ImageN Bicubic2 four-tap kernel

## Context

The pinned GeoServer `InterpolationPolicy` maps the OGC cubic method to ImageN
`INTERP_BICUBIC_2`. Exposing cubic from a generic or guessed spline would produce observable
sample differences. The local pinned ImageN dependency bytecode defines its separable four-tap
kernel with parameter A=-1.0.

## Decision

Implement that exact piecewise kernel for distances below two source pixels and apply it
separably over a clamped 4x4 neighborhood. Use source pixel-centre coordinates in both the
GeoTIFF store scaling path and the post-store output-CRS warp. Preserve all supported scalar
types: integer output is rounded and type-clamped, while Float32 and Float64 retain floating
output. Exclude configured no-data and non-finite contributors and renormalize the remaining
weights; emit configured no-data or fail closed if the remaining weight cannot represent a
sample. Keep all pixel, band, sample, and byte arithmetic checked.

Accept uniform and losslessly equal Lat/Long or EPSG:3857 E/N XML/KVP cubic requests only after
both execution paths are available, preserving the axis pair until it is checked against the
coverage CRS. Advertise the cubic conformance profile and method alongside nearest and linear.
Quadratic, lost-area, barycentric, differing spatial-axis kernels, cross-CRS axes, and
temporal-axis interpolation remain rejected.

## Consequences

GeoTIFF scaling and supported output-CRS reprojection now use the same source-pinned cubic
semantics. Unit tests pin the two nonzero half-pixel weights and an impulse result, an actual
GeoTIFF store query pins edge behavior, and an HTTP GetCoverage request pins protocol-to-store
execution. Live differential evidence remains required before final compatibility acceptance.
