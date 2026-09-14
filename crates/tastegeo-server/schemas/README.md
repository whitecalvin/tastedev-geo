# Embedded OGC schema resources

This directory contains the GML 2.1.2, 3.1.1, and 3.2.1 XML Schema documents and the XLink
schema distributed with the pinned GeoServer source baseline. The server embeds the files into the
binary and exposes only exact inventory paths below `/schemas/`; unknown or traversal-shaped paths
return `404`.

The resources retain their original notices and schema text. They are vendored so generated WFS
application schemas remain resolvable without HTTP redirects or server-side network access.
The repository disables Git whitespace diagnostics only for this imported tree so upstream
documentation whitespace remains intact; build-time validation still enforces the bounded,
entity-free schema inventory.
