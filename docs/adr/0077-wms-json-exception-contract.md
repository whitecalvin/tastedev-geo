# ADR 0077: WMS JSON exception contract

## Status

Accepted.

## Decision

- WMS accepts `EXCEPTIONS=JSON` and `EXCEPTIONS=application/json` case-insensitively. Errors remain
  HTTP 200, matching the WMS compatibility status contract, with media type `application/json`.
- The bounded document contains `version` and an `exceptions` array. Each exception contains
  `code`, `locator`, and `text`; JSON serialization provides escaping and output-size enforcement.
- Unknown WMS operations use the captured reference message and locator semantics. XML remains the
  default. The later bounded BLANK and INIMAGE decisions extend the version-specific capabilities
  advertisement without changing the JSON envelope.
- Live JSON comparison is semantic (object key order and numeric representation normalization),
  not an exact serialized-byte hash.

## Evidence and limits

- Direct reference observations established that both accepted JSON aliases return the same root
  and exception field structure. Image exception modes fall back to XML when an operation error
  lacks valid bounded map dimensions or a supported image format.
- The committed baseline now contains 15 requests. The new reference/candidate JSON fixture has
  exact status, media type, version, code, locator, and text semantics. Overall semantic body
  parity increases from 6/14 to 7/15.
