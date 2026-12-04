FROM rust:1.100-bookworm AS builder
WORKDIR /app
RUN apt-get update && apt-get install -y --no-install-recommends pkg-config \
    && rm -rf /var/lib/apt/lists/*
COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN cargo build --release --locked

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && useradd -r -u 10001 app \
    && mkdir -p /data && chown app:app /data
COPY --from=builder /app/target/release/memoria-mcp /usr/local/bin/jorgito
USER app
ENV MEMORIA_DB=/data/memoria.db
ENV BIND_ADDR=0.0.0.0:3000
ENV RUST_LOG=info
EXPOSE 3000
VOLUME ["/data"]
ENTRYPOINT ["/usr/local/bin/jorgito"]
CMD ["--http"]
