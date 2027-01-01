# Hugging Face Space image for jyotish-api (REST + MCP after wave-3a).
#
# Expected build context layout (the Space repository root -- see
# README-HF.md "Space repo layout" for how the subset is assembled):
#   Dockerfile                  (this file, copied to the Space root)
#   ephe/sepl_18.se1            (measured subset, see EPHE-SUBSET.md)
#   ephe/semo_18.se1
#   Cargo.toml                  (workspace root)
#   Cargo.lock                  (required by --locked)
#   crates/                     (all workspace members: 24 engine/platform
#                                crates, jyotish-api and the umbrella)
#   LICENSE, NOTICE
#
# Option A is implemented here: build from sources committed to the Space
# repo. Option B (prebuilt binary via Git LFS + thin Dockerfile) is
# documented in README-HF.md and intentionally not used.
#
# Toolchain: the workspace is developed on rustc 1.92; both stages stay
# on Debian bookworm so the builder glibc matches the runtime glibc.

FROM rust:1.92-bookworm AS builder

WORKDIR /build

# Subset sources (see README-HF.md for the exact crate list and for the
# re-derivation steps after wave-3a changes jyotish-api dependencies).
COPY Cargo.toml ./Cargo.toml
COPY Cargo.lock ./Cargo.lock
COPY crates ./crates

# Build the release binary from the jyotish-api manifest. --locked makes
# a stale crates/jyotish-api/Cargo.lock fail loudly instead of silently
# resolving different dependency versions inside the Space build.
# The find fallback tolerates a future workspace-membership change
# (detached target dir vs. root target dir); only the jyotish-api binary
# has this exact name under a release directory.
RUN cargo build --release --locked --manifest-path crates/jyotish-api/Cargo.toml \
    && BIN="$(find . -path '*/target/release/jyotish-api' -type f | head -n 1)" \
    && test -n "$BIN" \
    && install -m 0755 "$BIN" /usr/local/bin/jyotish-api \
    && strip /usr/local/bin/jyotish-api \
    && ls -l /usr/local/bin/jyotish-api

FROM debian:bookworm-slim

# ca-certificates for outbound HTTPS (none required by the API itself,
# kept for TLS parity with hosted tooling); curl is installed solely for
# the HEALTHCHECK below (bookworm-slim ships neither curl nor wget).
# Fallback if curl is ever dropped: use wget with the same URL, or a
# shell /dev/tcp probe -- update HEALTHCHECK accordingly.
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/*

# Non-root runtime user. The server is not expected to write to disk;
# /app only needs to be readable by this user.
RUN groupadd --system --gid 10001 appgroup \
    && useradd --system --uid 10001 --gid appgroup --home-dir /app appuser

WORKDIR /app

COPY --from=builder /usr/local/bin/jyotish-api /usr/local/bin/jyotish-api
COPY --chown=appuser:appgroup ephe/ ./ephe/
COPY --chown=appuser:appgroup crates/jyotish-api/samples/ ./samples/
COPY --chown=appuser:appgroup LICENSE NOTICE ./

# PORT: HF assigns the listening port via this variable (app_port 7860
# in the Space README frontmatter must match). EPHE_PATH points at the
# bundled subset (1800-2399 CE coverage; see EPHE-SUBSET.md).
# EPHE_PATH must be set explicitly: the binary's repo-relative default
# (`ephe`) is not guaranteed to resolve from the runtime working
# directory, which would otherwise fall through to the C library's
# silent Moshier path.
ENV PORT=7860 \
    EPHE_PATH=/app/ephe \
    SAMPLES_DIR=/app/samples

EXPOSE 7860

USER appuser

HEALTHCHECK --interval=30s --timeout=5s --start-period=20s --retries=3 \
    CMD curl -fsS "http://127.0.0.1:${PORT:-7860}/" || exit 1

# Binary modes (crates/jyotish-api/src/main.rs): "serve" (default, REST
# on PORT, plus the HTTP MCP transport at POST /mcp/) or "mcp" (stdio,
# for local agent processes). The Space serves REST and HTTP MCP from
# the same "serve" process.
CMD ["jyotish-api", "serve"]
