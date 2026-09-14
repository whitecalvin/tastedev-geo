# ADR 0073: Crate directory naming

## Status

Accepted.

## Decision

Every direct child directory of `crates/`, Cargo package name and workspace dependency
key uses `tastegeo-<logical-crate-name>`. For example, the `tastegeo-catalog` package is
stored in `crates/tastegeo-catalog`, and the `tastegeo-server` package is stored in
`crates/tastegeo-server`.

Rust maps package hyphens to underscores, so source imports use the corresponding
`tastegeo_<logical_crate_name>` identifier, such as `tastegeo_catalog::Catalog`.

New workspace crates must follow this convention when created. Scripts and release
metadata must refer to the prefixed physical path and must not infer that the package
name is identical to the directory name.

## Consequences

The repository presents a consistent TasteGeo namespace at the filesystem, Cargo and
Rust import boundaries. This is an intentional crate API rename. Path dependencies,
package selectors, binary paths, release configuration and source-binding tools must
use the prefixed names. Cargo's `crates/*` workspace member glob remains valid and
requires no special-case member list.
