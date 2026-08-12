# ADR 0236: SSRF-safe outbound resolution and redirects

## Status

Accepted as a reusable security and HTTP transport foundation. Remote COG composition, the generic
bounded GET lifecycle, and service-specific external WMS/WFS runtime integration are verified for
the local no-network profile. Live egress and reference differential evidence remain pending.

## Context

An exact hostname allowlist does not prevent a permitted name from resolving to loopback, private,
link-local, or other non-routable infrastructure. Validating only the first DNS answer permits mixed
answer sets, and validating an address before allowing an automatic redirect creates another route
around the original decision. Environment proxy discovery can similarly redirect an apparently
safe target through an unreviewed trust boundary.

GeoServer's URL-check configuration supplies an administrator-visible ordered allowlist, but it is
not by itself a DNS rebinding or redirect defense. The Rust implementation needs a transport-neutral
contract that external WMS/WFS clients and remote raster readers can apply consistently without
placing complete URLs or credentials in diagnostics.

## Decision

`security::OutboundEndpointPolicy` accepts bounded sets of canonical hosts and ports and requires
HTTPS by default. Initial validation rejects credentials, fragments, non-HTTP schemes, trailing-dot
aliases, excessive locations, and targets outside the exact host/port sets. The supplied and
canonical initial forms must both pass the catalog URL-check callback. The server exposes a narrow
composition function so a catalog snapshot and network policy must agree.

DNS resolution remains explicit. At most 16 unique answers are accepted, and every answer must pass
a conservative globally-routable classifier. The result is a bounded socket-address set intended
for client connection pinning. Empty, duplicate, mixed public/private, and special-address sets fail
closed. A client must disable environment proxies and automatic redirects.

Redirect handling is explicit and capped at five hops. Relative locations are joined to the current
canonical URL, HTTPS downgrade is rejected, and host, port, URL-check, DNS validation, and address
pinning must be repeated for every hop. Stable error variants never contain the candidate location.
The validated endpoint deliberately omits `Debug` to reduce accidental URL disclosure.

The remote COG reader uses the shared address classifier and already resolves every answer, disables
proxies and redirects, and pins the approved hostname to a validated address. External WMS/WFS
clients use the separate `outbound-http` crate. Its production transport bounds DNS, connect, and
whole-request time; disables proxy discovery and automatic redirects; requests identity encoding;
rejects duplicate, malformed, or oversized response metadata; and streams into a fixed body
ceiling. A transport trait makes the full resolution/pinning/redirect sequence testable without
network access. Capabilities parsing, atomic catalog publication, typed WFS `GetFeature`, WMS
`GetMap`, and bounded WMS `GetFeatureInfo` all reuse this client. A no-network vertical test makes
both the WFS and WMS runtime follow a first-hop redirect toward a host outside the exact allowlist.
Both fail before a second transport attempt, do not count an accepted response, and map the failure
to a stable non-disclosing datastore error.

## Consequences

Split-horizon services that resolve to private infrastructure are not reachable through this core
policy. Such deployments require a separately reviewed egress gateway design rather than weakening
the shared classifier. The conservative IPv6 policy may reject newly assigned special ranges until
they are reviewed and covered by tests. DNS validation and pinning prevent the common time-of-check
to time-of-use rebinding path but do not claim control over resolver infrastructure, TLS trust-store
quality, response decompression, content parsing, or service-specific resource ceilings; clients
must enforce those independent boundaries.
