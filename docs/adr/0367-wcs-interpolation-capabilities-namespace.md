# ADR 0367: WCS interpolation capabilities use the observed extension namespace

## Context

The configured GeoServer emits WCS 2.0.1 `InterpolationMetadata` and
`InterpolationSupported` elements in `https://www.opengis.net/wcs/interpolation/1.0`.
The candidate emitted the same values in the older
`http://www.opengis.net/WCS_service-extension_interpolation/1.0` namespace. XML namespace
identity is semantic, so prefix-equivalent comparison correctly reported a mismatch.

The request parser separately accepts the GeoServer XML request extension namespace used by
the existing scaling/interpolation fixtures. Changing that input contract together with the
Capabilities serializer would reject compatible requests.

## Decision

Emit the configured-reference HTTPS interpolation namespace only for WCS Capabilities extension
elements. Keep the existing bounded request parser namespace contract unchanged. Pin the output
namespace in the WCS serializer test and verify a fresh HTTP Capabilities capture by comparing the
resolved namespace URI rather than the prefix spelling.

Do not copy the reference server's full CRS registry or advertise profiles and formats without an
executable candidate path. Those remaining broad Capabilities differences stay explicit partial
support rather than being hidden by over-advertising.

## Consequences

The interpolation extension subtree now has the same namespace identity as the configured
reference while existing XML GetCoverage interpolation requests remain compatible. This closes one
structural difference but does not make the complete WCS Capabilities body exact.
