# Deterministic Serif fallback

The renderer embeds the unmodified Noto Serif CJK 2.002 Regular and Bold
collections under the SIL Open Font License in `LICENSE_OFL.txt`.
`provenance.json` pins the official source URLs, lengths and SHA-256 hashes.
Collection face 1 is Noto Serif CJK KR. Both collection hashes match the
read-only reference-server inventory recorded in the render parity evidence.

The reference server renders its logical Serif and missing Arial with this
physical family. TASTEGEO uses the embedded face for logical or unavailable
Serif families, while explicit DejaVu families keep their existing faces.
Font discovery does not read host directories or use network requests.

These files preserve the complete collection and its glyph coverage. The
font match does not certify matching label placement, hinting, shaping or
all map pixels; those are separate comparison results.
