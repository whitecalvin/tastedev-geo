# Coverage-guided fuzzing

This is an independent Cargo workspace because libFuzzer requires a supported Unix-like host and
nightly Rust. The normal workspace remains pinned to its declared stable MSRV.

Reproduce the bounded CI campaigns on a supported host:

```text
rustup toolchain install nightly-2026-08-01 --profile minimal
cargo install --locked cargo-fuzz --version 0.13.2
cargo +nightly-2026-08-01 fuzz run geometry_parsers -- -max_total_time=120 -rss_limit_mb=2048
cargo +nightly-2026-08-01 fuzz run geotiff_open -- -max_total_time=120 -rss_limit_mb=2048
cargo +nightly-2026-08-01 fuzz run service_parsers -- -max_total_time=120 -rss_limit_mb=2048
```

`service_parsers` exercises bounded common KVP, WFS/WCS XML request context, CQL, OGC Filter XML,
and SLD/SE entry points with the same raw input. Corpus and crash artifacts are intentionally
ignored. Any crash must be minimized, converted into
an always-on regression without retaining sensitive data, and resolved before release. The Windows
development host cannot build the upstream libFuzzer shim; scheduled Ubuntu CI is the authoritative
execution environment.
