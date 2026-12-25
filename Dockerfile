# ============================================================
# vedic-jyotish (jyotish-api) — Docker build for Hugging Face Spaces / Web
# ============================================================
FROM rust:1-slim-bookworm AS builder

RUN apt-get update && \
    apt-get install -y --no-install-recommends \
        build-essential \
        pkg-config \
        libssl-dev \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY crates/ crates/

RUN cargo build --release -p jyotish-api --bin jyotish-api && \
    strip target/release/jyotish-api

FROM debian:bookworm-slim AS runtime

RUN apt-get update && \
    apt-get install -y --no-install-recommends \
        ca-certificates \
        libssl3 \
    && rm -rf /var/lib/apt/lists/*

RUN adduser --disabled-password --gecos '' appuser
WORKDIR /app

COPY --from=builder /app/target/release/jyotish-api ./jyotish-api
COPY --from=builder /app/crates/jyotish-api/samples ./samples
COPY ephe/sepl_18.se1 ephe/semo_18.se1 ./ephe/
RUN chown -R appuser:appuser /app

USER appuser
EXPOSE 7860

ENV PORT=7860 \
    EPHE_PATH=/app/ephe \
    SAMPLES_DIR=/app/samples \
    RUST_LOG=info

CMD ["./jyotish-api", "serve"]
