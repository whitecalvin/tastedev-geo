# ADR 0392: Serialize the reference WCS ImageN tile worker

## Status

Superseded by ADR 0393 on 2026-08-20. Serialization was a useful diagnostic mitigation but did not
remove the defect.

## Context

Revision 4 stopped after 14,897 seconds and 35,080 paired requests because the reference
`WCS-GetCoverage` workload returned one HTTP 500 response. The preserved reference log showed an
ImageN `RasterAccessor` bounds exception while `AlgebraOpImage`, `BorderOpImage`, and
`ScaleNearestOpImage` were producing the GeoTIFF response.

The source GeoTIFF remained readable with a stable digest. The reference JVM had bounded heap,
tile recycling was disabled, and the same request normally succeeded. A fresh high-frequency run
reproduced the same HTTP 500 at request 8,889 while the configured ImageN tile scheduler used seven
workers. This makes the failure an intermittent rendered-image tile-boundary execution problem,
not a TasteGeo, PostGIS, source-file, or request-contract failure.

## Decision

Set the reference GeoServer global image-processing `tileThreads` value to `1`, retain a reversible
copy of the prior configuration, and restart the reference JVM before qualification. Do not change
the WCS request, error budget, source coverage, or response tolerance.

Add `tools/test-reference-wcs-qualification.ps1` as a bounded, reproducible reference gate. It
supports the exact WCS request alone or the revision-4 WMS/WFS/WMTS/WCS sequence, records only safe
status/media/digest counters, and persists its result atomically outside the endurance checkpoint.

Require all of the following before starting a new zero-state revision 4 run:

- 10,000 consecutive standalone WCS responses with zero errors;
- 1,000 reference mixed iterations, 4,000 requests, with zero errors;
- a 300-second exact reference/candidate mixed run with zero errors; and
- an idle scheduled task, no owned worker/server process, preserved prior failure evidence, and the
  existing memory/error-budget/no-resume preflight contract.

## Consequences

The reference image pipeline trades tile-level parallelism for deterministic qualification. WCS
throughput must therefore be evaluated from the new 24-hour evidence rather than assumed from the
old setting. The change is reversible through the retained configuration copy, but it must not be
reverted or otherwise changed while revision 4 is running.

The completed qualification recorded 10,000 standalone WCS requests, 4,000 reference mixed
requests, and 740 reference/candidate pairs with zero errors. These results authorize a fresh run;
they do not make the 24-hour endurance or final release gate pass. The failed checkpoint remains
separate evidence and is never resumed or merged with the new run.

That fresh run later failed after 3,176 seconds and 7,377 pairs when WMS returned XML instead of
the requested image. Its preserved log contained the same raster-bounds exception through a WMS
warp/scale/mosaic graph. The second failure disproved tile-worker concurrency as the root cause.
The worker count was restored to seven after the collision-safe cache-key patch in ADR 0393, and
only the qualification performed with that restored value is used to authorize the next run.
