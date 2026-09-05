# ADR 0017: Catalog snapshot to composite OWS bootstrap

## Status

Accepted for the read-only core profile.

## Decision

- Server bootstrap imports the configured data directory read-only, validates the catalog, assembles vector and raster registries, and publishes one immutable WMS/WFS handler snapshot.
- Stores that cannot be assembled remain stable issues. Their stores, resources, layers and dependent layer groups are removed from the active capabilities catalog so unavailable data is never advertised as online.
- WFS combines every active vector store through a public-name router and discovers its published schemas before handler publication. Namespace URIs must come from the imported catalog; bootstrap does not invent namespace mappings.
- WMS receives the same active catalog and exact store-name vector/raster registries. The composite handler dispatches only by the already parsed OGC service identifier and remains behind the common authentication, default-deny authorization, request-limit, audit and metrics boundary.
- Bootstrap failures expose only stable categories. Data paths, connection values and backend diagnostics are not included in public errors.
- The executable requires `GEOSERVER_DATA_DIR`, installs the composite handler, becomes ready only after successful bootstrap, and uses graceful operating-system signal shutdown. Default-deny security remains active when no concrete authenticator/policy adapter is configured.

## Consequences

The production binary no longer starts as a diagnostic echo server when a valid catalog is available. WMS and WFS capabilities and execution use one consistent store snapshot. Operators must configure an authentication adapter before OGC requests are usable in production; anonymous access is not implicitly enabled. Hot reload, service metadata import and atomic swap of a newly assembled handler remain follow-up work.
