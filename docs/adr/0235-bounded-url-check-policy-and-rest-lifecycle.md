# ADR 0235: Bounded URL-check policy and REST lifecycle

## Status

Accepted for the core REST and outbound-policy foundation. Live reference differential and remote
WMS/WFS transport integration are pending.

## Context

The pinned `GeoServer` source exposes ordered `RegexURLCheck` rules through `/rest/urlchecks` and
uses them as an allowlist. When URL checks are globally enabled, an empty rule list, an empty
location, disabled rules, and unmatched locations are denied. Java `String.matches` applies each
regular expression to the complete location. The controller supports JSON, XML, and HTML reads plus
JSON/XML create, partial update, and delete. A missing primitive `enabled` field becomes false in the
observed REST tests, including an otherwise empty update.

Runtime-managed catalog state already provides validation-before-publication, a serialized mutation
gate, persist-before-publish durable state, and immutable generation snapshots. A separate mutable
URL-check file or lock would duplicate those consistency boundaries.

## Decision

The catalog snapshot contains an ordered URL-check configuration with a globally enabled default.
It admits at most 256 rules. Names, descriptions, expressions, and candidate locations have fixed
byte ceilings. Names exclude control characters and path separators. Expressions compile through
Rust's non-backtracking regex engine with bounded compiled-program limits and are wrapped for
full-location matching. Invalid persisted or submitted expressions fail closed without echoing the
expression in errors or audit events.

The REST API implements bounded JSON/XML parsers and escaped JSON/XML/HTML representations. Create,
rename/update, and delete execute through the shared catalog mutation gate and durable
persist-before-publish path. Duplicate creation is 409, missing resources are 404, missing required
create fields and empty update expressions are 400, and successful creation returns the rule name
with a relative `Location`. Partial update retains absent name, description, and expression fields;
the absent primitive enabled field becomes false to match the pinned controller tests. A rename that
would duplicate another rule is rejected instead of creating ambiguous duplicate identities.

The matching API reproduces the configuration-level behavior: disabling the global policy allows
all locations, while an enabled policy allows only a full match from an enabled rule. This API is a
policy primitive only. It does not perform network access or claim DNS rebinding, redirect, resolved
IP, credential, response-size, or timeout enforcement.

The read-only data-directory importer recognizes the exact `security/urlchecks.xml` path. A bounded
depth-three, node-limited streaming parser preserves rule order, global and per-rule enablement,
descriptions, and expressions without changing the source file. It rejects DTD and processing
instructions, unknown or duplicate structure, attributes, excessive rules, invalid booleans,
unsafe names, and expressions that cannot compile before the catalog can activate.

## Consequences

URL-check CRUD is atomic, durable, authorized, bounded, and available to future external WMS/WFS
clients without storing secrets. Rust regex syntax intentionally does not implement all Java
backtracking constructs; rejected expressions are a security-conscious partial-compatibility gap.
The stricter name boundary and duplicate-rename rejection are also unapproved differences, not
silent equivalence claims. Exposing the global enabled toggle, integrating the matcher with an
SSRF-safe resolver/client and redirect loop, and capturing live reference responses remain required
before external-linkage completion.
