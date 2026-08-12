# ADR 0177: confined read-only REST resource profile

## Status

Accepted for the core profile.

## Context

The pinned `ResourceController` exposes data-directory resources through GET/HEAD,
directory and metadata representations, plus write/copy/move/delete operations. This
surface is security-sensitive because resources may contain active web content, large
files, symlinks, or traversal sequences.

GeoServer-RS receives an already canonicalized data-directory root. The first release
must preserve the source data directory's read-only migration boundary and must not
infer permission to mutate it.

## Decision

- Implement authenticated GET and HEAD for `/rest/resource` and nested paths with a
  distinct default-deny `REST/resource` read grant.
- Accept bounded, unique `operation=default|metadata` and `format=html|json|xml` query
  parameters. Directory children are capped at 10,000, sorted, and escaped.
- Reject control characters, backslashes, drive/URI separators, empty, dot, parent,
  oversized path segments, and paths over 2 KiB. Canonicalized targets must remain
  beneath the configured canonical root, including through symlinks.
- Serve only regular files. Open the canonical target first, verify its handle metadata,
  and enforce the configured total output ceiling. A producer reads 64 KiB chunks into a
  capacity-two channel; response drop or the request deadline terminates the producer and
  closes the file even when a client stops consuming. HTML and JavaScript resources are
  forced to `text/plain`; every file response uses attachment disposition.
- Do not return absolute host paths, source configuration, environment values, or
  backend errors. Missing roots and resources use bounded non-disclosing statuses.
- Do not implement PUT/COPY/MOVE/DELETE until a separate writable runtime path,
  atomic mutation protocol, recovery evidence, and explicit authorization contract
  exist.

## Consequences

The core profile can inspect and stream bounded data-directory resources without making
the source directory writable or permitting path escape. Files beyond the configured
total ceiling, full servlet MIME equivalence, timestamps/parent/absolute link metadata, non-UTF-8
names, and all mutation operations remain pending. `REST-DISC-035` and `REST-001`
therefore remain partial until live authenticated differential evidence also exists.
