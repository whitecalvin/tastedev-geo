FROM rust:1.99.0-bookworm@sha256:114c7a4425406451c2866b6aafe69fe29b1b298832db1277d411ac73c82d04d6 AS builder
WORKDIR /build
COPY Cargo.toml Cargo.lock rust-toolchain.toml ./
COPY LICENSE.md NOTICE.md ./
COPY crates ./crates
RUN cargo build --locked --release --package tastegeo-server

FROM debian:bookworm-slim@sha256:abd67ffcfa541b485a3dff59865ab629aa048a6c613e639d36e7456b0b229241 AS runtime
COPY --from=builder /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/ca-certificates.crt
COPY --from=builder /build/target/release/tastegeo-server /usr/local/bin/geoserver-rs
COPY --from=builder /build/LICENSE.md /usr/share/licenses/tastegeo/LICENSE.md
COPY --from=builder /build/NOTICE.md /usr/share/licenses/tastegeo/NOTICE.md
WORKDIR /
USER 10001:10001
ENV GEOSERVER_RS_LISTEN_ADDRESS=0.0.0.0:8081
EXPOSE 8081
HEALTHCHECK --interval=30s --timeout=3s --start-period=10s --retries=3 CMD ["/usr/local/bin/geoserver-rs", "--health-check"]
ENTRYPOINT ["/usr/local/bin/geoserver-rs"]
CMD []
