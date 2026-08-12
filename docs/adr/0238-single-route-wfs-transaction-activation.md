# ADR 0238: WFS transactions activate only across one atomic route

## Context

The WFS transaction parser, executor, authorization boundary, and PostGIS mutation implementation
already exist. Production catalog assembly publishes resources through nested `RoutedVectorStore`
instances, however, and independently constructed relation stores cannot provide one atomic database
transaction across multiple routes. Advertising Transaction unconditionally would therefore claim a
stronger contract than the runtime can honor.

LockFeature has a separate concern: a process-local default manager is useful for isolated tests but
must not make production capabilities claim an explicitly managed locking service.

## Decision

`RoutedVectorStore` remains read-only by default. It may enable transaction delegation only when it
has exactly one route and that backend advertises Transactions, Insert, Update, and Delete together.
The transaction wrapper validates the public type and rewrites it to the native type for query,
insert, update, and delete. Adding any route disables delegation. Nested single-route stores preserve
the same rule, allowing catalog assembly to connect one published PostGIS feature type without
weakening atomicity.

The WFS handler derives transaction availability from the complete datastore capability set and
rejects unavailable Transaction requests before XML parsing. WFS 2.0 Capabilities advertises
Transaction and `ImplementsTransactionalWFS=TRUE` only in that state. LockFeature is advertised only
when both a vector store and an explicitly supplied lock backend exist; its default manager is not
advertised. WFS 1.0/1.1 remain read-only because the implemented mutation parser is the bounded WFS
2.0 profile.

## Consequences

One published transactional route now has a truthful production write path and public capability
contract. ADR 0239 subsequently generalizes this boundary to multiple routes only when they share
one backend that can open one transaction spanning all mapped relations. Different backend
identities remain fail-closed. Durable shared lock operation still
requires the explicit PostGIS lock backend. Live PostGIS routing, reference differential,
multi-process lock recovery, and multi-route atomicity remain release evidence gaps and must not be
marked complete.
