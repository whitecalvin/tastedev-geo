# ADR 0022: Data directory service metadata

## Status

Accepted for the read-only core profile.

## Decision

- The importer reads only the global root `wms.xml` and `wfs.xml` service documents for the initial non-virtual-service profile.
- Imported metadata is kept beside the validated catalog graph in `CatalogImport`, because service presentation metadata is not a datastore reference and must not weaken catalog integrity rules.
- A service title is required, trimmed, free of control characters and limited to 1024 bytes. The optional abstract is limited to 16 KiB. Invalid or missing titles produce a deterministic issue and retain the safe built-in fallback.
- Existing bounded XML handling rejects DTD, declared entities, processing instructions, symlinks and oversized files. Only predefined XML character references are decoded.
- Bootstrap constructs WMS and WFS handlers from the same import result. A reload publishes service metadata, catalog and store registries in one handler snapshot or preserves the previous generation on failure.
- Response serializers escape imported strings at the XML output boundary.

## Consequences

Global WMS/WFS titles and abstracts survive data-directory migration and atomic reload without exposing unrelated settings. Workspace virtual-service overrides, contact/provider details, keywords, fees, access constraints and service-specific operation limits remain explicit follow-up work.
