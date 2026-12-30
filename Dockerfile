# ============================================================
# vedic-jyotish (jyotish-api) — Docker build for Hugging Face Spaces / Web
# ============================================================
FROM rust:1-slim-bookworm AS builder

RUN apt-get update && \
    apt-get install -y --no-install-recommends \
        build-essential \
        ca-certificates \
        curl \
        pkg-config \
        libssl-dev \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY crates/ crates/

# Fetch the real Swiss Ephemeris century files (not Xet/LFS pointers) from the
# pinned public source commit and verify hashes before building.
RUN mkdir -p ephe && \
    curl -fsSL https://raw.githubusercontent.com/Dhruvil-8/vedic-jyotish/e23deb1/ephe/sepl_18.se1 -o ephe/sepl_18.se1 && \
    curl -fsSL https://raw.githubusercontent.com/Dhruvil-8/vedic-jyotish/e23deb1/ephe/semo_18.se1 -o ephe/semo_18.se1 && \
    printf '%s  %s\n' \
      '0b7e416e3c1be9e6a0dd1d711dae7f7685793a0e7df13f76363a493dc27b6ea1' ephe/sepl_18.se1 \
      'ecfa54dbf5bc0b5a9bc3e04ed28629a821e98625eacae38f4070593bba0e2980' ephe/semo_18.se1 \
      | sha256sum -c -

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
COPY --from=builder /app/ephe ./ephe
RUN chown -R appuser:appuser /app

USER appuser
EXPOSE 7860

ENV PORT=7860 \
    EPHE_PATH=/app/ephe \
    SAMPLES_DIR=/app/samples \
    RUST_LOG=info

CMD ["./jyotish-api", "serve"]
