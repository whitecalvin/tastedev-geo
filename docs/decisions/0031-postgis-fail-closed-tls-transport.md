# ADR 0031: Fail-closed PostGIS TLS transport

## Status

Accepted for transport selection and certificate verification. Live TLS endpoint evidence remains pending.

## Decision

- `postgis-transport` is the only product connection and cancellation adapter used by `store-postgis` and `lock-postgis`.
- `sslmode=require` creates a Rustls client with the platform native root store, safe protocol versions, certificate-chain validation, and hostname validation. Query cancellation uses the same transport class as its original connection.
- Explicit `sslmode=disable` remains available for isolated development or test deployments. Missing mode and downgrade-capable `prefer`/`allow` are rejected before connecting; the product never silently falls back from TLS to cleartext.
- Connection parsing, trust-store, handshake, cancellation, and backend failures map to stable non-disclosing errors. Connection strings and certificate diagnostics are not returned or logged.
- An explicit policy override exists for trusted integration harnesses. Production adapters call the configuration-derived fail-closed entry point.

## Consequences

The previous unconditional `NoTls` product path is removed from normal stores, dedicated transactions, lock leases, streaming cancellation, and mutation cancellation. Unit tests prove mode selection and downgrade rejection, while existing cleartext integration tests explicitly identify themselves as isolated harness traffic. The current configured endpoint does not declare a non-downgradable SSL mode, so certificate/hostname handshake, custom/private CA, certificate rotation, and TLS cancellation against a live endpoint remain unverified release evidence. TLS is therefore implemented but not marked fully operationally verified.
