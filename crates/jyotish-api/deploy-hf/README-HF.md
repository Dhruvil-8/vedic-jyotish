---
title: Vedic Jyotish API
emoji: 🕉️
colorFrom: yellow
colorTo: red
sdk: docker
app_port: 7860
license: agpl-3.0
pinned: false
---

# vedic-jyotish -- Hugging Face Space package

Docker Space for the `jyotish-api` service: a PyJHora-compatible Vedic
astrology engine with REST endpoints and an MCP endpoint over HTTP.

The service is ready to deploy. It exposes the hosted-parity API surface plus
an additive extension surface under `/api/v1/ext/`.

## What the Space serves

- REST: chart (full/complete/rasi/varga), dasha, panchanga, muhurtha verdict, strength, sphutas, doshas, argala, yogas,
  compatibility, longevity, transits, Tajaka, eclipses, samples, and the
  extension endpoints.
- MCP over HTTP at `POST /mcp/` (JSON-RPC 2.0) and transport info at
  `GET /mcp/`. The tool count is reported live by `GET /mcp/` and by
  `GET /api/v1/capabilities`.
- Health check at `GET /`.

## Space repository layout

The Space repo (Docker SDK) must contain:

```
Dockerfile                  copied from this deploy package
.dockerignore               copied from this deploy package
Cargo.toml                  workspace root
Cargo.lock                  required by the --locked build
crates/                     all workspace members (engine crates + jyotish-api
                            + the vedic-jyotish umbrella)
ephe/sepl_18.se1            1800-2399 Sun segment (measured subset)
ephe/semo_18.se1            1800-2399 Moon segment
LICENSE
NOTICE
```

Every workspace member is required: after the extension surface was added,
the API depends on all engine crates.

## Sync steps

1. Copy `Dockerfile` and `.dockerignore` from this directory to the Space
   repository root.
2. Copy the workspace `Cargo.toml` and `Cargo.lock` from the project root.
3. Copy the whole `crates/` directory (source only; remove `target/` and
   `examples/` harnesses if present).
4. Copy the repository's `ephe/` directory (the full Swiss data set is
   already bundled there; see `EPHE-SUBSET.md` for subset options).
5. Copy `LICENSE` and `NOTICE`.
6. Commit and push to the Space. The Docker build runs
   `cargo build --release --locked --manifest-path crates/jyotish-api/Cargo.toml`.

## Environment variables

| Variable | Recommended on HF | Meaning |
|---|---|---|
| `PORT` | set by HF (`7860`) | REST listen port |
| `EPHE_PATH` | `/app/ephe` (baked into the image) | Swiss Ephemeris `.se1` directory |
| `SAMPLES_DIR` | `/app/samples` (baked into the image) | Sample payload directory |
| `RATE_LIMIT_PER_MIN` | optional (default 120) | Default per-IP tier |
| `API_KEYS` | optional | Comma-separated keys; enables the gate |
| `REQUIRE_API_KEY` + `API_SECRET_KEY` | optional | Hosted-parity single-key alternative |
| `TRUSTED_PROXY` | `true` behind the HF proxy | Makes the rate limiter read `x-forwarded-for` / `x-real-ip`. Set only when a proxy you control terminates the connection and sanitizes those headers |
| `PHOTON_URL` | optional | Override the Photon geocoder URL used by `/search_city` |

If `API_KEYS` is set, every route except `/` and `/api/v1/capabilities`
requires `x-api-key`; HTTP MCP is gated too.

## Build notes

- The image builds Rust from source against Debian bookworm (glibc-matched
  builder and runtime).
- The Swiss Ephemeris C library is compiled as part of the build.
- A free-CPU HF build is slow (release build of the whole workspace plus the
  C library). If the build timeout is a problem, the fallback is a thin
  Dockerfile that copies a prebuilt Linux binary via Git LFS; source builds
  are preferred for provenance.
- Free Spaces sleep after inactivity; the first request after a sleep can take
  tens of seconds. Agents should retry.

## Smoke checklist

```bash
# health
curl -fsS https://<space>.hf.space/

# capabilities (implemented/planned, auth state, extension inventories)
curl -fsS https://<space>.hf.space/api/v1/capabilities

# full chart (Delhi sample)
curl -fsS -X POST https://<space>.hf.space/api/v1/chart/full \
  -H 'Content-Type: application/json' \
  -d @crates/jyotish-api/samples/chart_full.json
# expect Moon Aquarius 6.782481, SAV total 337

# canonical aggregate (new web/desktop/skill contract)
curl -fsS -X POST https://<space>.hf.space/api/v1/chart/complete \
  -H 'Content-Type: application/json' \
  -d @crates/jyotish-api/samples/chart_full.json
# expect schema "vedic-jyotish/chart-complete/1", panchanga, strength, doshas, yogas, moon

# panchanga
curl -fsS -X POST https://<space>.hf.space/api/v1/chart/panchanga \
  -H 'Content-Type: application/json' \
  -d '{"date":"01/01/1990","time":"12:34","lat":28.6139,"lon":77.209,"timezone_offset_hours":5.5}'
# expect tithi 5, nakshatra Shatabhisha, observed sunrise near 07:18, vedic_time

# muhurtha verdict
curl -fsS -X POST https://<space>.hf.space/api/v1/chart/muhurtha/evaluate \
  -H 'Content-Type: application/json' \
  -d '{"date":"01/01/1990","time":"12:34","lat":28.6139,"lon":77.209,"timezone_offset_hours":5.5,"activity":"travel","direction":"East"}'
# expect score, quality, tarabala/chandrabala when birth Moon is supplied, recommendation

# MCP over HTTP
curl -fsS -X POST https://<space>.hf.space/mcp/ \
  -H 'Content-Type: application/json' \
  -d '{"jsonrpc":"2.0","id":1,"method":"tools/list","params":{}}'

# city search (Photon)
curl -fsS 'https://<space>.hf.space/search_city?q=Delhi'
```

If `/search_city` returns 502, the Space cannot reach Photon; pass explicit
coordinates instead.

## Fair use and privacy

- Per-IP rate limits are enforced (chart core 20/min, dasha and MCP 30/min,
  panchanga and search 60/min, default 120/min).
- API-key gating is available for private deployments.
- Request bodies are not logged.
- `/search_city` sends the query to Photon (OpenStreetMap); point
  `PHOTON_URL` at a self-hosted instance if that is not acceptable.

## License

AGPL-3.0-or-later. See `LICENSE` and `NOTICE` in the Space repository.
