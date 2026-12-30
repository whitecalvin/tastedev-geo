# ADR 0376: License TasteGeo under GPL-2.0-or-later

> Superseded by [ADR 0597](0597-gpl-3-license.md) for the license version.

## Context

The release gate required an explicit product license and copyright holder. TasteGeo implements a Rust OGC compatibility profile developed with reference to GeoServer behavior and source contracts. GeoServer is distributed under GPL version 2 or later.

## Decision

Name the product **TasteGeo** and license the complete Rust workspace under `GPL-2.0-or-later`.

Use this copyright notice:

```text
Copyright (c) 2026 GXSOFT Co., Ltd.
```

Every workspace crate inherits the SPDX license expression from `[workspace.package]`. The repository includes the complete GPL version 2 terms, a product notice, upstream attribution, and dependency license checks. Existing upstream files keep their original notices and license terms.

## Consequences

TasteGeo may be used and distributed commercially under the GPL. Distribution of object code or container images must satisfy the corresponding-source and notice obligations of the selected license. This decision closes the missing-license selection blocker but does not replace the remaining OGC, differential, OCI, hosted, endurance, signing, or distributed release evidence.

The release evidence path materializes four distinct fixed-policy artifacts: project license,
dependency licenses, third-party notices, and an exact-commit corresponding-source ZIP. It first
binds the source and candidate image to strict hosted network-isolated build evidence, runs the
pinned dependency license policy, inventories every non-workspace dependency without repository
URLs, verifies required source files and rejects tracked symlinks or credential files, and persists
only a four-check PASS report. Duplicate JSON, source/image splicing, and output overwrite are
fail-closed. The workflow-dispatch job signs that report with pinned Cosign and GitHub OIDC. A local
unsigned PASS report is preparation evidence only and is not a signed final component.
