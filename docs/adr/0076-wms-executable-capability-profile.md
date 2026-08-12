# ADR 0076: WMS executable capability profile

## Status

Accepted.

## Decision

- WMS 1.3 advertises the three operations present in the captured reference core document:
  GetCapabilities, GetMap, and GetFeatureInfo. GetLegendGraphic remains executable by direct
  request but is advertised only in the WMS 1.1.1 SLD-extension profile, together with
  DescribeLayer.
- The root Layer advertises the four CRS transformations implemented by the core registry:
  EPSG:4326, EPSG:3857, EPSG:5179, and EPSG:5186. Child layers retain their native CRS declaration
  and inherit the executable output CRS profile.
- The candidate does not copy the reference's thousands of CRS declarations, additional image and
  feature-info encodings, exception modes, inactive layers, or vendor extensions unless their
  complete execution path is available and verified.

## Evidence and limits

- WMS unit tests verify the 1.3 operation set, all four core CRS values, the 1.1.1 extension
  operations, and existing map/raster reprojection behavior.
- A fresh candidate capture now has three WMS 1.3 operations, matching the reference operation
  count and names. It has seven explicit CRS entries (four inherited root entries and three active
  native entries), versus 8,015 entries in the broad reference catalog.
- The reference has 28 named layers and 50 styles while the candidate truthfully exposes three
  active layers and three styles. Unavailable file stores remain omitted rather than guessed.
