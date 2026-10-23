# Deterministic font policy

The basic bitmap profile keeps the fixed `font8x8` glyph set. SLD outline labels use only the bundled, hash-pinned DejaVu and Noto CJK faces under `resources/fonts`; host font directories, font discovery, locale and network resources are not consulted.

Explicit DejaVu family requests select the corresponding bundled face. Logical SansSerif and Dialog select Noto Sans CJK KR. Logical Serif and the reference-compatible missing-family fallback select Noto Serif CJK KR. Bold requests select the corresponding bold face. Font provenance and license files accompany each family.

Outline labels use statically linked FreeType 2.13.3 for unhinted font outlines and visual metrics, with Rustybuzz 0.20.1 for OpenType glyph positioning and kerning. GPOS adjustments are rounded to 16.16 device units before glyph positions accumulate. The shared bounded renderer fills their nonzero-winding paths. GeoServer's antialiased WMS path fills glyph outlines rather than drawing cached glyph bitmaps; these paths are distinct verification cases. Halos use bounded parallel Bezier outlines and round joins. SLD charSpacing and spaceAround affect placement; negative spaceAround bypasses collision reservation but retains the label-count limit. Partial labels outside the final display pixel are rejected.

Input text length, symbol size, label count, geometry and pixel-operation limits continue to bound rendering. Label masks are clipped to glyph bounds; active edges are evaluated only in the subrows they cross.

FreeType is statically built from the pinned sources in `resources/vendor/freetype-sys`. The local build script uses optional libz-sys header metadata instead of a missing relative header directory; when absent it uses the build environment’s standard headers. Linux product compilation has not been qualified by this Windows validation. The upstream source, copied-file hashes, build correction and licenses are recorded there. No system FreeType installation is required.

Portions of this software are copyright © 2024 The FreeType Project (www.freetype.org). All rights reserved. This product uses the FreeType License option retained in `resources/vendor/freetype-sys/freetype2/docs/FTL.TXT`; the alternative GPL text is retained as upstream source material. Rustybuzz and the Rust FreeType bindings use the MIT license. See the bundled font license files for DejaVu and Noto attribution.

The default SLD language() value is null when GetMap omits LANGUAGE. An explicit bounded LANGUAGE value is bound to a request-local style copy; it never changes the shared catalog style.
