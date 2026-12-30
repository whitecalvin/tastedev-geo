# Shapefile test fixture

The four base64 files are a byte-preserving test-only encoding of GeoServer's bundled
`data/release/data/shapefiles/states` sample. They keep the independent Rust checkout
self-contained while exercising the same SHP, SHX, DBF, and PRJ bytes used by the
reference source tree.

The fixture is distributed under the repository's `GPL-3.0-or-later` license and is
covered by the upstream attribution in `NOTICE.md`. Tests decode it only into an owned
temporary directory and delete that directory when each test completes.
