# ADR 0074: Trusted forwarded client address

## Status

Accepted.

## Decision

- Forwarding headers are ignored unless the directly connected peer belongs to an explicitly
  configured trusted proxy network.
- RFC 7239 `Forwarded` is preferred over `X-Forwarded-For` when both are present. The chain is
  walked right-to-left and the first address outside trusted networks becomes the audit client.
- The supported `for` value is an IPv4/IPv6 literal with an optional port. Quoted bracketed IPv6
  is accepted. Obfuscated identifiers, `unknown`, escaped quoted strings, missing/duplicate `for`
  parameters, malformed values, chains over 64 nodes, and combined header bytes over 8 KiB fail
  closed.
- The resolved address remains audit context only and never becomes an unbounded metric label.

## Evidence and limits

Unit regressions cover untrusted-peer header ignoring, trusted X-Forwarded-For traversal, RFC 7239
IPv4 and quoted IPv6, standard-header precedence, and malformed/unknown rejection. PROXY protocol
and forwarding host/proto reconstruction are outside this client-address decision.
