# ADR 0357: Executable WMS layer-group legends

## Status

Accepted.

## Context

The reference advertises a PNG LegendURL for each of four synthetic layer-group styles. The candidate omitted those links because its legend planner resolved only catalog layers and one source style.

## Decision

- Resolve a layer-group request only for its exact `default-style-{group}` synthetic style or an omitted style.
- Resolve each member to its explicit group style or catalog default style, with a maximum of 64 members.
- Parse every resolved SLD through the existing bounded parser and combine its rules into one legend render plan.
- Continue applying image, command, raster-operation, and output-size limits to the combined result.
- Advertise the same encoded 20 by 20 PNG LegendURL used by the executable planner.

## Evidence

- WMS 26 tests pass, including group planning and composed PNG rendering.
- A focused authenticated server test exercises the HTTP request through catalog resolution, multiple SLD parsing, composition, PNG encoding, and response Content-Type.
- Formatting and WMS/server all-target/all-feature Clippy with warnings denied pass.
- A fresh configured-data-dir capture contains 50 LegendURL elements, matching the reference count; all 50 have the executable 20x20 PNG structure.

## Consequences

Every advertised WMS style, including synthetic group styles, now has a corresponding bounded executable legend route. Large groups and unknown synthetic styles fail closed.
