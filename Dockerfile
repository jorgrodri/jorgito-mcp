# syntax=docker/dockerfile:1
FROM rust:1.100-bookworm AS builder
WORKDIR /app
RUN apt-get update && apt-get install -y --no-install-recommends pkg-config \
    && rm -rf /var/lib/apt/lists/*
COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN --mount=type=cache,target=/app/target \
    --mount=type=cache,target=/usr/local/cargo/registry \
    cargo build --release --locked \
    && cp /app/target/release/memoria-mcp /app/memoria-mcp-bin

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && useradd -r -u 10001 app \
    && mkdir -p /data && chown app:app /data
COPY --from=builder /app/memoria-mcp-bin /usr/local/bin/jorgito
USER app
ENV MEMORIA_DB=/data/memoria.db
ENV BIND_ADDR=0.0.0.0:3000
ENV RUST_LOG=info
EXPOSE 3000
# Sin VOLUME: Dokploy debe montar un volumen persistente en /data desde la UI
ENTRYPOINT ["/usr/local/bin/jorgito"]
CMD ["--http"]
