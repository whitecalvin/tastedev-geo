# ADR 0324: Filter XML element namespace integrity

## Status

Accepted for the bounded filter profile.

## Context

The Filter XML parser previously discarded element prefixes and namespace bindings before semantic
interpretation. A foreign namespace could therefore reuse a recognized local element name and reach
the standard filter path. WFS XML POST extraction also serialized a nested Filter without namespace
declarations inherited from its request envelope, which made strict standalone parsing impossible.

## Decision

- Resolve namespaces while building the bounded XML tree and reject undeclared prefixes.
- Accept Filter roots only when unbound for legacy compatibility, bound to the OGC Filter 1.x
  namespace, or bound to the FES 2.0 namespace.
- Require every filter expression element to share the root Filter namespace. Permit GML geometry
  and temporal elements only in GML 3.2 for FES 2.0 and the legacy GML namespace for OGC Filter 1.x.
- Reject legacy PropertyName/FeatureId/GmlObjectId names in a FES 2.0 namespace and FES 2.0
  ValueReference/ResourceId names in the OGC namespace. Unbound legacy documents retain both
  vocabularies for established compatibility.
- Resolve every non-namespace attribute. Require ordinary Filter/FES/GML attributes to be unbound,
  and require a namespaced GML `id` to use exactly the namespace of its GML element. Continue to
  reject duplicate local attribute names before semantic interpretation.
- Validate standalone GML roots against the two supported GML namespaces.
- When WFS XML POST extracts a nested Filter, copy its bounded inherited namespace declarations onto
  the serialized Filter root before invoking the shared parser. Preserve declarations already local
  to the Filter.
- Apply the same self-contained extraction rule to an SLD/SE Rule Filter. Reject conflicting
  document-level namespace declarations instead of selecting one by parse order.

## Verification

Filter tests accept correctly namespaced and legacy-unbound inputs and reject foreign roots,
foreign children, undeclared prefixes, cross-version vocabulary, wrong GML versions, and foreign
standalone GML. The complete 21-test filter and 64-test WFS suites pass. An authenticated HTTP WFS
test rejects a foreign-namespace FeatureId filter while preserving valid OGC exact-row selection.
Style tests preserve an inherited OGC namespace for a valid Rule Filter and reject a foreign one.
Attribute regressions reject foreign `rid`, GML object `id`, `srsName`, and `uom`, while WFS temporal
tests preserve valid GML `id` on a TimePeriod.
Related all-target/all-feature Clippy checks pass with warnings denied and formatting is clean.

## Consequences

Element local names can no longer cross namespace trust boundaries, and strict parsing remains
compatible with WFS POST and SLD namespace inheritance. Broader schema validation and live reference
differentials remain separate work.
