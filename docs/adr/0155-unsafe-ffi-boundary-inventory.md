# ADR 0155: Unsafe and FFI boundary inventory gate

## Context

The security matrix represented native FFI review only as external pending evidence. It did not
detect a new workspace unsafe block, native extern declaration, or transitive Cargo package with a
`links` contract before release review.

## Decision

Inventory every locked dependency package that exposes a Cargo `custom-build` target by exact
package name and version, in addition to the narrower `links` inventory. The verifier rejects an
empty, malformed, duplicate, added, removed, or version-drifted build-script set before inspecting
workspace unsafe boundaries or release imports.

Inventory the exact name/version set of all resolved build dependencies as a separate execution
boundary. Release import verification must first build the current server with Cargo's locked and
offline modes while discarding raw build output, then inspect that resulting PE artifact. Offline
Cargo resolution prevents an undeclared registry fetch but does not prove that arbitrary build-script
subprocesses were network-sandboxed.

Maintain a versioned, non-release `docs/unsafe-ffi-inventory.json` containing every package in
locked Cargo metadata with a non-empty `links` value. Each entry fixes the package name, exact
version, links contract, and a bounded boundary category. The automated runner rejects invalid or
duplicate entries, any set or version drift, unlocked metadata failure, any direct unsafe or native
extern boundary, and any crate/binary/fuzz root missing compiler-enforced `forbid(unsafe_code)`.

Register this runner as automated security case `FFI-002`. Keep `FFI-001` external-pending: an
inventory and zero direct workspace unsafe code do not constitute a source-level audit of native
cryptography, SQLite, compression, target glue, build scripts, or shipped binary linkage.

On Windows, the explicit release-binary switch additionally requires the already-built optimized
server PE import table, as read by the installed LLVM object reader, to match an exact uppercase
DLL allowlist. The platform and binary requirement is fail-closed; this mode is separate from the
portable CI inventory case.

## Consequences

Native-link dependency drift and introduction of direct workspace unsafe code fail CI until they
receive an explicit review and inventory update. The inventory contains dependency identity only,
not local paths, environment values, endpoints, credentials, or connection strings. Independent
native source review, Linux/OCI binary linkage verification, hosted fuzzing, and a zero
high/critical report remain required for release. The verified Windows import set is platform-
specific evidence and must not be generalized to the release container.

ADR 0400 adds the fail-closed intake and decision contract for that independent semantic review. It
does not change `FFI-001` to automated or close it without actual external signed evidence.
