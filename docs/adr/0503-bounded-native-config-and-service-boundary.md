# ADR 0503: Bounded native configuration and service boundary

- Status: accepted
- Date: 2026-08-28

## Context

The server previously read runtime paths only from process environment. `GEOSERVER_DATA_DIR` could
be relative, so a service-manager working-directory change could select different data. There was no
non-secret configuration document for Windows Service, systemd, or launchd, and no guarded Windows
service installation contract.

## Decision

Add optional `GEOSERVER_RS_CONFIG_FILE` support with these rules:

- the path is absolute and names a non-empty, bounded, regular non-link UTF-8 JSON file;
- schema version 1 has an exact, unknown-field-denying shape;
- it contains only public runtime paths, listen/online values, and the data-watch boolean;
- credentials, tokens, database URLs, and authorization values are not accepted fields;
- process environment overrides the corresponding document field;
- the resolved data directory must be an existing absolute directory and is canonicalized before any
  catalog, cache, state, or watcher bootstrap;
- health-check mode can resolve the configured listener without requiring data bootstrap.

Provide guarded NSSM-based Windows Service install/remove tools. They default to LocalService, use
the bounded config path, configure restart and console-stop timeouts, reject an existing service, and
perform no mutation without `-Apply`. Removal requires the registered application to equal the
explicit expected binary. Provide hardened systemd and launchd templates, but keep Linux and macOS
at preview until actual-host evidence exists.

## Consequences

Native startup no longer depends on the caller's current directory. A Windows diagnostic can prove
configuration-only startup, readiness, WMS access, cache/state writability, and output redaction in a
separate working directory. It remains `release_evidence=false` and cannot prove service-account ACLs
or graceful Windows Service shutdown. Those checks require a later administrator-authorized service
qualification. Docker, GitHub workflows, and revision 4 are unaffected.
