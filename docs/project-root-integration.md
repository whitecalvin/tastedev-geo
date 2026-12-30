# Project root integration

## Authoritative root

`tastegeo-server` is the authoritative Git and Rust workspace root. The former
composite workspace kept the Rust repository in `geoserver-rust/rust`; imported
tools now resolve `Cargo.toml`, `target`, `docs`, and `tests` directly from this
repository root.

The current root copies of `IMPLEMENTATION_PLAN.md`, `IMPLEMENTATION_STATUS.md`,
and `RELEASE_READINESS.md` remain authoritative. The larger historical copies
from the composite workspace are retained under
`docs/project-history/geoserver-rust-root/` so that earlier decisions and
evidence references are not lost or mistaken for current release promotion.

## Imported tracked inputs

- Project instructions and scope: `AGENTS.md`, `PROJECT_GOALS.md`,
  `MASTER_IMPLEMENTATION_PROMPT.md`, and `CODEX_PROMPTS.md`
- Value-free environment template: `.env.example`
- License support: `LICENSES/` and `THIRD_PARTY_NOTICES.md`; the existing root
  `LICENSE.md` is the complete product license text (see ADR 0597)
- Legacy project documentation merged into `docs/` without overwriting existing
  files
- Reference contracts and fixtures merged into `tests/` without overwriting the
  two newer normalized capability fixtures
- Missing reference, differential, PostGIS, CITE, and endurance utilities merged
  into `tools/`; existing newer tools were retained

Imported PowerShell utilities were mechanically rebased only where they assumed
the former `rust/` child directory. Their behavior and fixture contracts were
otherwise preserved.

## Local-only inputs

The following directories are copied into the new root for continued local
qualification but intentionally ignored by Git:

- `geoserver/`: the reference GeoServer checkout, including its own Git state
- `.qualification/`: preserved qualification workspaces
- `.qualification-evidence/`: preserved execution evidence

The local `.env` is also copied and ignored. Only `RUST_PROJECT` and a
workspace-relative `GEOSERVER_SOURCE` path were rebound to the new root; secret
and connection values were not emitted or rewritten.

## Deliberately excluded outputs

The migration does not import `.runtime/`, top-level `target/`, `.tools-cache/`,
`*-source-*`, `rust-qual-*`, JVM crash logs, or generated Maven `target/`
directories. These are reproducible or historical execution outputs rather than
source, contracts, or accepted evidence.

The former `geoserver-rust` directory must remain in place until the integrated
root checks pass and any required external backup has been confirmed. Its later
removal is a separate destructive operation and is not part of this integration.
